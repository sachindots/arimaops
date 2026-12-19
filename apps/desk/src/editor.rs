use crate::{common::*, process, workspace::*};
use std::os::fd::AsRawFd;
pub const MAX: usize = 160 * 1024;
pub fn files(root: &Path) -> Result<Vec<String>> {
    let bytes = output(
        git_cmd(root).args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ]),
        &[],
    )?;
    let mut paths: Vec<_> = bytes
        .split(|&b| b == 0)
        .filter_map(|x| std::str::from_utf8(x).ok())
        .filter(|n| allowed(n))
        .map(String::from)
        .collect();
    paths.sort();
    paths.dedup();
    Ok(paths)
}
// Resolve each component from a pinned directory. Never follow a renderer-supplied link.
fn at(dir: &fs::File) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", dir.as_raw_fd()))
}
fn parent(root: &Path, n: &str) -> Result<(fs::File, PathBuf)> {
    ensure!(allowed(n), "Select a listed source file.");
    let open = |p: &Path| {
        fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
            .open(p)
            .context("Open the real folder first. Links are refused.")
    };
    let mut fd = open(root)?;
    let mut parts = n.split('/');
    let end = parts.next_back().unwrap();
    for part in parts {
        ensure!(
            part.len() <= 255,
            "That name is too long for this file system."
        );
        fd = open(&at(&fd).join(part))?;
        ensure!(
            at(&fd).join(".git").symlink_metadata().is_err(),
            "Open nested repositories separately."
        );
    }
    ensure!(
        end.len() <= 255,
        "That name is too long for this file system."
    );
    let p = at(&fd).join(end);
    Ok((fd, p))
}
pub fn read(root: &Path, n: &str) -> Result<String> {
    let (_dir, p) = parent(root, n)?;
    let f = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(p)
        .context("Cannot open this file. Refresh the list and use the real path.")?;
    let m = f.metadata()?;
    ensure!(
        m.is_file() && m.nlink() == 1 && m.len() <= MAX as u64,
        "Choose a regular text file up to 160 KiB."
    );
    let mut text = String::new();
    f.take(MAX as u64 + 1)
        .read_to_string(&mut text)
        .context("Choose a UTF-8 text file.")?;
    ensure!(
        text.len() <= MAX && !text.contains('\0'),
        "Binary or oversized file."
    );
    Ok(text)
}
pub fn create(root: &Path, n: &str) -> Result<()> {
    ensure!(
        allowed(n)
            && !n.starts_with(':')
            && n.trim() == n
            && !n.contains('\\')
            && !n.split('/').any(|x| x.starts_with('.')),
        "Use a visible file name relative to this project."
    );
    let (_dir, path) = parent(root, n)?;
    ensure!(
        process::capture(
            git_cmd(root).args(["check-ignore", "-q", "--", n]),
            &[],
            5,
            65536
        )?
        .0 == 1,
        "Choose a file inside this project that Git can track."
    );
    fs::OpenOptions::new()
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .write(true)
        .create_new(true)
        .open(path)
        .context("File already exists or cannot be created.")?;
    Ok(())
}
pub fn diff(n: &str, old: &str, new: &str) -> Result<String> {
    let tmp = tempfile::tempdir()?;
    fs::write(tmp.path().join("before"), old)?;
    fs::write(tmp.path().join("after"), new)?;
    let (code, out, _) = process::capture(
        Command::new("diff")
            .env("LC_ALL", "C")
            .current_dir(tmp.path())
            .args([
                "-u",
                "--label",
                &format!("a/{n}"),
                "--label",
                &format!("b/{n}"),
                "before",
                "after",
            ]),
        &[],
        8,
        2 << 20,
    )?;
    ensure!(matches!(code, 0 | 1), "Cannot compare files.");
    Ok(String::from_utf8(out)?)
}
pub fn head(root: &Path, n: &str) -> Result<String> {
    let current = read(root, n)?;
    let name = format!("HEAD:{n}");
    if let Ok(size) = git(root, &["--no-replace-objects", "cat-file", "-s", &name]) {
        ensure!(
            size.parse::<usize>()? <= MAX,
            "Previous file exceeds the 160 KiB limit."
        );
        let bytes = output(
            git_cmd(root).args(["--no-replace-objects", "cat-file", "blob", &name]),
            &[],
        )?;
        ensure!(
            !bytes.contains(&0) && bytes.len() <= MAX,
            "Cannot compare this version as text."
        );
        let text = diff(n, std::str::from_utf8(&bytes)?, &current)?;
        Ok(if text.is_empty() {
            "No text changes against HEAD.".into()
        } else {
            text
        })
    } else {
        Ok(format!(
            "No readable HEAD version. Showing the current file as added.\n{}",
            diff(n, "", &current)?
        ))
    }
}
pub fn proposal(root: &Path, n: &str, base: &str, text: &str) -> Result<String> {
    ensure!(
        text.len() <= MAX && !text.contains('\0') && files(root)?.iter().any(|x| x == n),
        "Choose an indexed text file up to 160 KiB."
    );
    let before = read(root, n)?;
    ensure!(
        hash(&before) == base,
        "File changed outside ArimaOps. Copy your edits and reload the latest version."
    );
    ensure!(before != text, "No changes to save.");
    diff(n, &before, text)
}
pub fn save(root: &Path, n: &str, base: &str, text: &str) -> Result<()> {
    proposal(root, n, base, text)?;
    let (dir, path) = parent(root, n)?;
    let f = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(&path)?;
    let m = f.metadata()?;
    ensure!(
        m.is_file()
            && m.nlink() == 1
            && m.uid() == unsafe { libc::getuid() }
            && m.mode() & 0o7200 == 0o200
            && unsafe { libc::flistxattr(f.as_raw_fd(), std::ptr::null_mut(), 0) } == 0,
        "Read-only, linked file or special metadata. Use an external editor."
    );
    let mut buf = vec![];
    f.take(MAX as u64 + 1).read_to_end(&mut buf)?;
    ensure!(hash(buf) == base, "Source changed.");
    let mut temp = tempfile::NamedTempFile::new_in(at(&dir))?;
    temp.write_all(text.as_bytes())?;
    if temp.as_file().metadata()?.gid() != m.gid() {
        ensure!(
            unsafe { libc::fchown(temp.as_raw_fd(), u32::MAX, m.gid()) } == 0,
            "Cannot preserve group."
        );
    }
    temp.as_file().set_permissions(m.permissions())?;
    temp.as_file().sync_all()?;
    let stamp = |m: &fs::Metadata| (m.dev(), m.ino(), m.ctime(), m.ctime_nsec());
    ensure!(
        stamp(&m) == stamp(&path.symlink_metadata()?),
        "File changed while saving."
    );
    temp.persist(path)?;
    dir.sync_all()?;
    Ok(())
}
pub fn candidate(n: &str, before: &str, answer: &str) -> Result<String> {
    let answer = if let Some(t) = answer
        .strip_prefix("```")
        .and_then(|t| t.strip_suffix("```"))
    {
        t.split_once('\n').context("Incomplete file.")?.1
    } else {
        answer
    };
    ensure!(
        before.chars().count() <= 14000
            && answer.chars().count() <= 23000
            && !answer.trim().is_empty()
            && !answer.contains("[Answer truncated]"),
        "File or response is too large, empty or incomplete."
    );
    let mut text = answer.trim_end_matches('\n').to_owned();
    if before.ends_with('\n') {
        text.push('\n')
    }
    if before.contains("\r\n") {
        text = text.replace("\r\n", "\n").replace('\n', "\r\n")
    }
    if n.ends_with(".json") {
        crate::checks::strict(&text).context("Syntax check failed.")?;
    } else if n.ends_with(".py") {
        let tmp = tempfile::tempdir()?;
        fs::write(tmp.path().join("candidate.py"), &text)?;
        let (code, _, err) = process::capture(
            Command::new("/usr/bin/python3")
                .env_clear()
                .current_dir(tmp.path())
                .args(["-I", "-S", "-B", "-m", "py_compile", "candidate.py"]),
            &[],
            6,
            65536,
        )?;
        ensure!(
            code == 0,
            "Syntax check failed. {}",
            limit(utf8(&err).lines().last().unwrap_or("Invalid data."), 150)
        );
    } else {
        bail!("Choose a Python or JSON file.")
    }
    Ok(text)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edit_files() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        initialize(root, true)?;
        create(root, "தமிழ்")?;
        for n in [
            "தமிழ்",
            "../x",
            "a/.hidden",
            "node_modules/x",
            "a/.env",
            "nonexistent/a",
        ] {
            assert!(create(root, n).is_err())
        }
        let f = root.join("தமிழ்");
        save(root, "தமிழ்", &hash(""), "two\n")?;
        assert!(head(root, "தமிழ்")?.contains("+two"));
        assert!(save(root, "தமிழ்", &hash(""), "oops").is_err());
        assert_eq!(fs::read_to_string(&f)?, "two\n");
        fs::hard_link(&f, root.join("link"))?;
        assert!(read(root, "link").is_err());
        std::os::unix::fs::symlink("/etc", root.join("outside"))?;
        assert!(read(root, "outside/passwd").is_err());
        Ok(())
    }
    #[test]
    fn syntax() -> Result<()> {
        assert!(candidate("a.json", "", "[]").is_ok());
        assert!(candidate("a.json", "", "[NaN]").is_err());
        if Path::new("/usr/bin/python3").exists() {
            assert!(candidate("a.py", "", "while").is_err());
            assert_eq!(candidate("a.py", "", "raise Exception")?, "raise Exception");
        }
        Ok(())
    }
}
