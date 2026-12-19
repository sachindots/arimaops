//! Convert user-selected bytes locally. No host path is accepted from the page.
use crate::{common::*, process};
use base64::{engine::general_purpose::STANDARD, Engine};

const MAX_FILE: usize = 6 * 1024 * 1024;
const MAX_TEXT: usize = 60000;

fn sandbox() -> Command {
    let mut c = Command::new("/usr/bin/bwrap");
    c.env_clear()
        .env("LANG", "C.UTF-8")
        .env("OMP_THREAD_LIMIT", "1")
        .args([
            "--unshare-all",
            "--die-with-parent",
            "--ro-bind",
            "/usr",
            "/usr",
            "--symlink",
            "usr/lib",
            "/lib",
            "--symlink",
            "usr/lib64",
            "/lib64",
            "--dev",
            "/dev",
            "--proc",
            "/proc",
            "--ro-bind-try",
            "/etc/fonts",
            "/etc/fonts",
            "--tmpfs",
            "/work",
            "--chdir",
            "/work",
            "--setenv",
            "TMPDIR",
            "/work",
        ]);
    c
}
fn convert(cmd: &mut Command, args: &[&str], input: &[u8]) -> Result<Vec<u8>> {
    cmd.args(["/usr/bin/prlimit", "--as=1073741824", "--cpu=20", "--"])
        .args(args);
    let (code, out, _) = process::capture(cmd, input, 25, 16 * 1024 * 1024)
        .context("The local document reader needs bubblewrap and the selected tool.")?;
    ensure!(
        code == 0,
        "Cannot read the document with {}. Check the format, permissions and installed tools.",
        args[0]
    );
    Ok(out)
}
fn ocr(data: &[u8]) -> Result<String> {
    let mut c = sandbox();
    let root = home().join(".local/opt/tesseract-5");
    let exe = if root.join("bin/tesseract").is_file() {
        c.arg("--ro-bind").arg(root).args([
            "/ocr",
            "--setenv",
            "LD_LIBRARY_PATH",
            "/ocr/lib/x86_64-linux-gnu",
            "--setenv",
            "TESSDATA_PREFIX",
            "/ocr/share/tesseract-ocr/5/tessdata",
        ]);
        "/ocr/bin/tesseract"
    } else {
        "/usr/bin/tesseract"
    };
    Ok(utf8(&convert(
        &mut c,
        &[exe, "stdin", "stdout", "-l", "eng", "--psm", "6"],
        data,
    )?))
}
fn pdf(data: &[u8], start: u64, force: bool) -> Result<String> {
    let info = utf8(&convert(&mut sandbox(), &["/usr/bin/pdfinfo", "-"], data)?);
    let count = info
        .lines()
        .find_map(|line| line.strip_prefix("Pages:")?.trim().parse::<u64>().ok())
        .context("Cannot count PDF pages.")?;
    ensure!(
        start > 0 && start <= count,
        "Choose a page between 1 and {count}."
    );
    let end = count.min(start.saturating_add(5));
    let mut out = String::new();
    for page in start..=end {
        let n = page.to_string();
        let mut body = if force {
            String::new()
        } else {
            utf8(&convert(
                &mut sandbox(),
                &[
                    "/usr/bin/pdftotext",
                    "-layout",
                    "-f",
                    &n,
                    "-l",
                    &n,
                    "-",
                    "-",
                ],
                data,
            )?)
        };
        let scan = body.trim().is_empty();
        if scan {
            let image = convert(
                &mut sandbox(),
                &[
                    "/usr/bin/pdftoppm",
                    "-png",
                    "-singlefile",
                    "-gray",
                    "-scale-to",
                    "3000",
                    "-f",
                    &n,
                    "-l",
                    &n,
                    "-",
                ],
                data,
            )?;
            body = ocr(&image)?;
        }
        out.push_str(&format!(
            "Page {page} of {count}{}\n{}\n\n",
            if scan { " · OCR" } else { "" },
            body.trim()
        ));
        if out.len() > 4 * MAX_TEXT {
            break;
        }
    }
    Ok(out)
}
fn word(data: &[u8]) -> Result<String> {
    let mut file = tempfile::NamedTempFile::new()?;
    file.write_all(data)?;
    let mut cmd = sandbox();
    cmd.arg("--ro-bind").arg(file.path()).arg("/word.docx");
    let xml = convert(
        &mut cmd,
        &["/usr/bin/unzip", "-p", "/word.docx", "word/document.xml"],
        &[],
    )?;
    let doc = roxmltree::Document::parse_with_options(
        std::str::from_utf8(&xml)?,
        roxmltree::ParsingOptions {
            nodes_limit: 250000,
            ..Default::default()
        },
    )?;
    let mut text = String::new();
    for node in doc.descendants().filter(|n| n.is_element()) {
        match node.tag_name().name() {
            "p" | "br" => text.push('\n'),
            "tab" => text.push('\t'),
            "t" => text.push_str(node.text().unwrap_or("")),
            _ => {}
        }
    }
    Ok(text)
}
fn table(data: &[u8], sep: u8) -> Result<String> {
    let mut reader = csv::ReaderBuilder::new().delimiter(sep).from_reader(data);
    let head = reader.headers()?.clone();
    ensure!(
        !head.is_empty() && head.len() <= 512,
        "Expected 1–512 columns."
    );
    let mut missing = vec![0; head.len()];
    let mut rows = 0;
    for row in reader.records() {
        rows += 1;
        for (cell, number) in row?.iter().zip(&mut missing) {
            if cell.trim().is_empty() {
                *number += 1
            }
        }
    }
    let columns = head
        .iter()
        .zip(missing)
        .map(|(name, n)| format!("{name} · {n} empty"))
        .collect::<Vec<_>>()
        .join("\n");
    Ok(format!("{rows} rows · {} columns\n{columns}", head.len()))
}
pub fn read(q: &V) -> Result<V> {
    let data = s(&q["data"]);
    ensure!(data.len() <= MAX_FILE / 3 * 4, "Choose a file up to 6 MiB.");
    let bytes = STANDARD.decode(data)?;
    let name = s(&q["name"]).to_lowercase();
    let ext = name.rsplit('.').next().unwrap_or("");
    let text = match ext {
        "pdf" => pdf(&bytes, q["start"].as_u64().unwrap_or(1), q["force"] == true)?,
        "png" | "jpg" | "jpeg" | "tiff" | "tif" | "webp" => {
            format!("OCR · English\n{}", ocr(&bytes)?)
        }
        "docx" => word(&bytes)?,
        "csv" | "tsv" if q["summary"] == true => {
            table(&bytes, if ext == "csv" { b',' } else { b'\t' })?
        }
        _ => String::from_utf8(bytes).context("Choose a PDF, DOCX, image or UTF-8 text file.")?,
    };
    ensure!(
        !text.contains('\0') && !text.trim().is_empty(),
        "The file contains binary data or no readable text."
    );
    let text = text.trim();
    let preview = limit(text, MAX_TEXT);
    Ok(json!({"text":preview,"truncated":preview.len()<text.len()}))
}

#[test]
fn local_documents() -> Result<()> {
    assert_eq!(
        table(b"a,b\n1,\n2,3", b',')?,
        "2 rows · 2 columns\na · 0 empty\nb · 1 empty"
    );
    assert!(read(&json!({"data":"AA==","name":"binary"})).is_err());
    assert_eq!(
        read(&json!({"name":"demo.md","data":STANDARD.encode("sample")}))?["text"],
        "sample"
    );
    Ok(())
}
