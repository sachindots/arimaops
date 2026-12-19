use serde_json::Value;
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn git(dir: &Path, args: &[&str]) -> Output {
    Command::new("git")
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args([
            "-c",
            "user.name=Tester",
            "-c",
            "user.email=local@example.invalid",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .output()
        .unwrap()
}
fn apply(root: &Path, args: &[&str]) {
    let out = git(root, args);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
fn init(root: &Path) {
    fs::create_dir_all(root).unwrap();
    apply(root, &["init", "-b", "main"]);
}
fn status(roots: &[&Path]) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_arimaops-desk"))
        .arg("--once")
        .args(roots)
        .env("GIT_DIR", "/invalid")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice::<Value>(&out.stdout).unwrap()["projects"].clone()
}
#[test]
fn independent_roots_aliases_and_index_protection() {
    let t = tempfile::tempdir().unwrap();
    let a = t.path().join("A");
    let b = t.path().join("B");
    init(&a);
    init(&b);
    fs::write(a.join("a space"), "base").unwrap();
    apply(&a, &["add", "."]);
    fs::write(a.join("a space"), "new value").unwrap();
    fs::write(a.join("a\nb"), "private untracked content").unwrap();
    let index = fs::read(a.join(".git/index")).unwrap();
    let projects = status(&[&a, &b, &a.join(".")]);
    assert_eq!(projects.as_array().unwrap().len(), 2);
    assert_eq!(projects[0]["branch"], "main");
    assert_eq!(projects[0]["head"], "unborn");
    for key in ["modified", "staged", "untracked"] {
        assert_eq!(projects[0][key], 1);
    }
    assert_eq!(projects[0]["total"], 2);
    assert_eq!(projects[0]["conflicts"], 0);
    assert_eq!(projects[0]["files"][0]["path"], "a space");
    assert_eq!(projects[0]["files"][1]["path"], "a\\nb");
    assert!(!projects.to_string().contains("private untracked content"));
    assert_eq!(projects[1]["total"], 0);
    assert_eq!(fs::read(a.join(".git/index")).unwrap(), index);
}
#[test]
fn genuine_unmerged_file_and_resolution() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    init(root);
    let commit = |s: &str| {
        fs::write(root.join("report writer.rs"), s).unwrap();
        apply(root, &["add", "."]);
        apply(root, &["commit", "-m", s]);
    };
    commit("base");
    apply(root, &["checkout", "-b", "review"]);
    commit("one");
    apply(root, &["checkout", "main"]);
    commit("two");
    assert!(!git(root, &["merge", "review"]).status.success());
    let p = &status(&[root])[0];
    assert_eq!(p["conflicts"], 1);
    assert_eq!(p["files"][0]["code"], "UU");
    assert_eq!(p["files"][0]["path"], "report writer.rs");
    apply(root, &["merge", "--abort"]);
    let next = &status(&[root])[0];
    assert_eq!(next["conflicts"], 0);
    assert_ne!(p["version"], next["version"]);
}
#[test]
fn bounded_list_and_escaped_snapshot() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    init(root);
    for i in 0..124 {
        fs::write(root.join(format!("{i}.txt")), "not shown").unwrap();
    }
    fs::write(root.join("!<img onerror=1>"), "private").unwrap();
    let p = &status(&[root])[0];
    assert_eq!(p["total"], 125);
    assert_eq!(p["files"].as_array().unwrap().len(), 120);
    let html = Command::new(env!("CARGO_BIN_EXE_arimaops-desk"))
        .arg("--snapshot")
        .arg(root)
        .output()
        .unwrap();
    let text = String::from_utf8(html.stdout).unwrap();
    assert!(!text.contains("!<img onerror=1>"));
    assert!(text.contains(r"!\u003cimg onerror=1\u003e"));
    assert!(text.contains("data-mode=\"snapshot\""));
}

#[test]
fn changes_outside_display_window_affect_revision() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    init(root);
    for n in 0..130 {
        fs::write(root.join(format!("{n:03}.txt")), "one").unwrap();
    }
    let first = status(&[root]);
    fs::write(root.join("129.txt"), "second").unwrap();
    let next = status(&[root]);
    assert_eq!(next[0]["files"].as_array().unwrap().len(), 120);
    assert_eq!(next[0]["total"], 130);
    assert_ne!(first[0]["version"], next[0]["version"]);
}
