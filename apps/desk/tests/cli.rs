use serde_json::Value;
use std::{
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn pilot_and_trial_in_disposable_home() {
    let d = tempfile::tempdir().unwrap();
    let cli = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_arimaops-desk"));
        cmd.env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", d.path())
            .env("TMPDIR", d.path());
        cmd
    };
    let trial = cli().arg("--trial").output().unwrap();
    assert!(trial.status.success());
    let result: Value = serde_json::from_slice(&trial.stdout).unwrap();
    assert_eq!(result["status"], "ready");
    assert!(result.get("ticket").is_none());
    for (input, ok) in [("\n", false), ("apply\n", true)] {
        let mut child = cli()
            .arg("--pilot")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let result = child.wait_with_output().unwrap();
        assert_eq!(
            result.status.success(),
            ok,
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&result.stdout).contains("Saved bytes"),
            ok
        );
    }
    let result = cli().args(["--serve-http", "7471"]).output().unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("requires --state"));
    assert!(!d.path().join(".local").exists());
}

#[test]
fn monitor_recovers_and_cleans_up() {
    use std::{
        fs,
        io::{BufRead, BufReader},
        os::unix::fs::PermissionsExt,
        time::{Duration, Instant},
    };
    let dir = tempfile::tempdir().unwrap();
    let [a, b, gone] = ["first", "second", "gone"].map(|name| dir.path().join(name));
    for root in [&a, &b] {
        assert!(Command::new("git")
            .args(["init", "--template=", "-q"])
            .arg(root)
            .status()
            .unwrap()
            .success());
    }
    let mut child = Command::new(env!("CARGO_BIN_EXE_arimaops-desk"))
        .arg("--monitor")
        .arg(&a)
        .arg(&b)
        .env("TMPDIR", dir.path())
        .env("HOME", dir.path())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    struct Monitor(std::process::Child);
    impl Drop for Monitor {
        fn drop(&mut self) {
            if self.0.try_wait().unwrap().is_none() {
                unsafe {
                    libc::kill(self.0.id() as i32, libc::SIGINT);
                }
                assert!(self.0.wait().unwrap().success());
            }
        }
    }
    let stdout = BufReader::new(child.stdout.take().unwrap());
    let monitor = Monitor(child);
    let url = stdout.lines().next().unwrap().unwrap();
    let page = url::Url::parse(&url).unwrap().to_file_path().unwrap();
    let folder = page.parent().unwrap();
    assert!(fs::read_to_string(&page)
        .unwrap()
        .contains("data-mode=\"live\""));
    assert_eq!(
        folder.metadata().unwrap().permissions().mode() & 0o777,
        0o700
    );
    let wait = |dirty: bool| {
        let start = Instant::now();
        loop {
            let js = fs::read_to_string(folder.join("monitor.js")).unwrap();
            assert!(!js.contains("private_file_body"));
            let data: Value = serde_json::from_str(
                js.strip_prefix("window.arimaUpdate(")
                    .unwrap()
                    .strip_suffix(");")
                    .unwrap(),
            )
            .unwrap();
            let rows = &data["projects"];
            if rows[0]["untracked"] == u8::from(dirty) && rows[1]["error"].is_string() == dirty {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(16), "{}", data);
            std::thread::sleep(Duration::from_millis(120));
        }
    };
    wait(false);
    fs::write(a.join("example"), "private_file_body").unwrap();
    fs::rename(&b, &gone).unwrap();
    wait(true);
    fs::remove_file(a.join("example")).unwrap();
    fs::rename(&gone, &b).unwrap();
    wait(false);
    drop(monitor);
    assert!(!folder.exists());
}
