use crate::{common::*, process, providers::plain};
pub fn check(root: &Path, path: &Path, command: &str, stop: &Stop) -> V {
    let mut cmd = Command::new("bwrap");
    cmd.current_dir(path)
        .env_clear()
        .envs(env::vars().filter(|(k, _)| {
            matches!(
                k.as_str(),
                "HOME" | "PATH" | "LANG" | "USER" | "LOGNAME" | "TZ"
            ) || k.starts_with("LC_")
        }))
        .args([
            "--ro-bind",
            "/",
            "/",
            "--dev",
            "/dev",
            "--proc",
            "/proc",
            "--tmpfs",
            "/tmp",
            "--bind",
        ])
        .arg(path)
        .arg(path);
    for name in installed(root) {
        let from = root.join(&name);
        let to = path.join(&name);
        if from.is_dir()
            && !from.is_symlink()
            && !to.is_symlink()
            && to.parent().is_some_and(|p| p.is_dir() && !p.is_symlink())
            && (!to.exists() || to.read_dir().is_ok_and(|mut it| it.next().is_none()))
        {
            if process::capture(Command::new("bwrap").arg("--help"), &[], 5, 262144)
                .is_ok_and(|(_, o, _)| utf8(&o).contains("--tmp-overlay"))
            {
                cmd.arg("--overlay-src")
                    .arg(from)
                    .arg("--tmp-overlay")
                    .arg(to);
            } else {
                cmd.arg("--ro-bind").arg(from).arg(to);
            }
        }
    }
    cmd.arg("--chdir").arg(path).args([
        "--unshare-net",
        "--unshare-pid",
        "--die-with-parent",
        "--new-session",
        "sh",
        "-c",
        command,
    ]);
    let mut tail = vec![];
    let mut total = 0;
    let code = process::pump(&mut cmd, &[], stop, 300, |data, _| {
        total += data.len();
        ensure!(total <= 64 << 20, "Check output limit reached.");
        tail.extend_from_slice(data);
        tail.drain(..tail.len().saturating_sub(20000));
        Ok(())
    });
    let output = plain(&utf8(&tail)).trim().to_string();
    let (ok, output) = match code {
        Ok(c) if c != 0 && output.starts_with("bwrap:") => (
            None,
            format!("Check could not run. {}", limit(&output, 3900)),
        ),
        Ok(c) => (
            Some(c == 0),
            output
                .chars()
                .skip(output.chars().count().saturating_sub(4000))
                .collect(),
        ),
        Err(_) if stop.load(Ordering::Relaxed) => (None, "Check stopped.".into()),
        Err(e) if e.to_string().contains("limit") => (Some(false), e.to_string()),
        Err(_) => (
            None,
            "Check could not run. Bubblewrap is missing or cannot start.".into(),
        ),
    };
    json!({"ok":ok,"output":output,"command":command,"at":now()})
}
/// Installed package folders a check may use: `node_modules` and `.venv` at the root, and
/// nested ones such as `frontend/node_modules` when Git ignores them.
fn installed(root: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = ["node_modules", ".venv"]
        .iter()
        .map(PathBuf::from)
        .collect();
    let args = [
        "ls-files",
        "--others",
        "--ignored",
        "--exclude-standard",
        "--directory",
        "-z",
    ];
    for n in crate::workspace::git(root, &args)
        .unwrap_or_default()
        .split_terminator('\0')
    {
        let rel = PathBuf::from(n.trim_end_matches('/'));
        let depth = rel.components().count();
        if (2..=3).contains(&depth)
            && rel
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
            && matches!(
                rel.file_name().and_then(|f| f.to_str()),
                Some("node_modules" | ".venv")
            )
        {
            found.push(rel)
        }
    }
    found
}
#[test]
fn nested_installed_packages_are_found() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("project");
    fs::create_dir(&root)?;
    crate::workspace::initialize(&root, true)?;
    fs::write(root.join(".gitignore"), "node_modules/\n.venv/\n")?;
    fs::create_dir_all(root.join("frontend/node_modules/.bin"))?;
    fs::create_dir_all(root.join("tools/x/y/node_modules"))?;
    fs::create_dir_all(root.join(".venv/bin"))?;
    let found = installed(&root);
    assert!(found.contains(&PathBuf::from("frontend/node_modules")));
    assert!(found.contains(&PathBuf::from(".venv")));
    assert!(!found.iter().any(|p| p.starts_with("tools/x/y")));
    let copy = dir.path().join("copy");
    fs::create_dir_all(copy.join("frontend"))?;
    fs::write(root.join("frontend/node_modules/.bin/marker"), "")?;
    let r = check(
        &root,
        &copy,
        "test -f frontend/node_modules/.bin/marker",
        &Stop::default(),
    );
    assert!(r["ok"] == true || r["ok"].is_null() && s(&r["output"]).contains("could not run"));
    Ok(())
}
#[test]
fn isolated_or_refused() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let copy = dir.path().join("copy");
    fs::create_dir(&copy)?;
    let r = check(
        dir.path(),
        &copy,
        "touch ../escape || echo isolated",
        &Stop::default(),
    );
    assert!(!dir.path().join("escape").exists());
    assert!(r["ok"] == true || r["ok"].is_null() && s(&r["output"]).contains("could not run"));
    Ok(())
}
use serde::de::{self, Deserialize, Deserializer, Visitor};
struct Unique(V);
impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct Check;
        impl<'de> Visitor<'de> for Check {
            type Value = Unique;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("unambiguous JSON")
            }
            fn visit_bool<E: de::Error>(self, v: bool) -> Result<Unique, E> {
                Ok(Unique(json!(v)))
            }
            fn visit_unit<E: de::Error>(self) -> Result<Unique, E> {
                Ok(Unique(V::Null))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Unique, E> {
                Ok(Unique(json!(v)))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Unique, E> {
                Ok(Unique(json!(v)))
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Unique, E> {
                Ok(Unique(json!(v)))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Unique, E> {
                Ok(Unique(json!(v)))
            }
            fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Unique, A::Error> {
                let mut v = vec![];
                while let Some(Unique(x)) = seq.next_element()? {
                    v.push(x)
                }
                Ok(Unique(V::Array(v)))
            }
            fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<Unique, A::Error> {
                let mut v = json!({});
                while let Some((k, Unique(x))) = map.next_entry::<String, Unique>()? {
                    if v.get(&k).is_some() {
                        return Err(de::Error::custom("Repeated JSON key."));
                    }
                    v[k] = x
                }
                Ok(Unique(v))
            }
        }
        d.deserialize_any(Check)
    }
}
pub fn strict(raw: &str) -> Result<V> {
    Ok(serde_json::from_str::<Unique>(raw)?.0)
}
pub fn json_check(before: &str, after: &str, rule: &V) -> Result<String> {
    let p = s(&rule["pointer"]);
    ensure!(
        p.starts_with('/') && !regex::Regex::new(r"~([^01]|$)")?.is_match(p),
        "Use a JSON pointer such as /limits/retries."
    );
    let expected = strict(s(&rule["expected"]))?;
    ensure!(
        strict(before)?.pointer(p) != Some(&expected),
        "Already passed on the original."
    );
    ensure!(
        strict(after)?.pointer(p) == Some(&expected),
        "The proposed JSON still fails your expected value check."
    );
    Ok(format!(
        "JSON value at {p} failed before and passed on the proposed file."
    ))
}
type Sources = BTreeMap<String, String>;
pub fn snapshot(root: &Path) -> Result<Sources> {
    let mut data = BTreeMap::new();
    let mut total = 0;
    for name in crate::editor::files(root)? {
        if !name.ends_with(".py")
            || name.split('/').any(|n| {
                n.starts_with('.')
                    || matches!(
                        n,
                        "venv" | "build" | "dist" | "node_modules" | "__pycache__"
                    )
            })
        {
            continue;
        }
        let text = crate::editor::read(root, &name)?;
        total += text.len();
        ensure!(
            total <= 4000000 && data.len() < 500,
            "Isolated checks support 500 Python sources totaling 4 MB."
        );
        data.insert(name, text);
    }
    ensure!(
        data.keys()
            .any(|k| k.starts_with("tests/") && k.rsplit('/').next().unwrap().starts_with("test")),
        "Expected tests/test*.py."
    );
    Ok(data)
}
fn suite(data: &Sources) -> Result<(Vec<String>, usize)> {
    let dir = tempfile::tempdir()?;
    for (n, v) in data {
        let p = dir.path().join(n);
        fs::create_dir_all(p.parent().unwrap())?;
        fs::write(p, v)?
    }
    let mut cmd = Command::new("/usr/bin/prlimit");
    cmd.env_clear()
        .current_dir(dir.path())
        .args([
            "--cpu=8",
            "--as=536870912",
            "--fsize=65536",
            "--nofile=128",
            "--",
            "/usr/bin/bwrap",
            "--unshare-all",
            "--die-with-parent",
            "--new-session",
            "--clearenv",
            "--ro-bind",
            "/usr/lib",
            "/usr/lib",
            "--symlink",
            "usr/lib",
            "/lib",
            "--ro-bind",
            "/usr/bin/python3",
            "/usr/bin/python3",
            "--ro-bind",
            "/usr/bin/prlimit",
            "/usr/bin/prlimit",
            "--dev",
            "/dev",
            "--size",
            "16777216",
            "--tmpfs",
            "/tmp",
            "--ro-bind",
        ])
        .arg(dir.path())
        .args(["/work", "--chdir", "/work"]);
    if Path::new("/usr/lib64").is_dir() {
        cmd.args([
            "--ro-bind",
            "/usr/lib64",
            "/usr/lib64",
            "--symlink",
            "usr/lib64",
            "/lib64",
        ]);
    }
    cmd.args([
        "/usr/bin/prlimit",
        "--nproc=48",
        "--",
        "/usr/bin/python3",
        "-S",
        "-B",
        "-m",
        "unittest",
        "discover",
        "-s",
        "tests",
        "-v",
    ]);
    let (code, out, err) = process::capture(&mut cmd, &[], 14, 65536)
        .context("Isolated runner unavailable. No host fallback.")?;
    let report = utf8(&err);
    ensure!(
        out.is_empty() && matches!(code, 0 | 1) && !report.contains("bwrap:"),
        "Isolated check stopped. {}",
        limit(&report, 140)
    );
    let mut names = vec![];
    let mut failures = 0;
    for l in report.lines() {
        if l.starts_with("====") || l.starts_with("----") {
            break;
        }
        if let Some((name, status)) = l.rsplit_once(" ... ") {
            match status {
                "ok" => {}
                "FAIL" => failures += 1,
                _ => bail!("Incomplete suite."),
            }
            names.push(name.to_string())
        }
    }
    let summary = if failures == 0 {
        "OK".into()
    } else {
        format!("FAILED (failures={failures})")
    };
    ensure!(
        !names.is_empty()
            && report.contains(&format!("Ran {} test", names.len()))
            && report.trim_end().ends_with(&summary)
            && (code == 0) == (failures == 0),
        "Invalid or incomplete suite."
    );
    names.sort();
    Ok((names, failures))
}
pub fn python(root: &Path, n: &str, base: &str, text: &str) -> Result<(Sources, String)> {
    let sources = snapshot(root)?;
    ensure!(
        !n.starts_with("tests/") && sources.get(n).is_some_and(|x| hash(x) == base),
        "Choose an unchanged source outside tests/."
    );
    let (names, count) = suite(&sources)?;
    ensure!(count > 0, "Original checks already pass.");
    let mut new = sources.clone();
    new.insert(n.into(), text.into());
    let (second, remaining) = suite(&new)?;
    ensure!(
        names == second && remaining == 0,
        "Tests changed or still failed."
    );
    Ok((
        sources,
        format!(
            "{count} failed before. All {} passed on the proposed copy.",
            names.len()
        ),
    ))
}
#[test]
fn strict_gate() {
    let rule = json!({"pointer":"/x~1y/0","expected":"3"});
    assert!(json_check("{}", r#"{"x/y":[3]}"#, &rule).is_ok());
    for t in [
        r#"{"x/y":[true]}"#,
        r#"{"x/y":[3],"x/y":[3]}"#,
        "[NaN]",
        "1e999",
    ] {
        assert!(json_check("{}", t, &rule).is_err())
    }
}
