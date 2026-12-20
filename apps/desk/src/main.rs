mod accounts;
mod artifacts;
mod bridge;
mod checks;
mod common;
mod companion;
mod copies;
mod copilot;
mod desktop;
mod desktop_screen;
mod diagnostics;
mod documents;
mod editor;
mod extensions;
mod http;
#[cfg(test)]
mod journeys;
mod mcp;
mod monitor;
mod pilot;
mod plan;
mod process;
mod providers;
mod review;
mod runs;
mod screen;
mod storage;
mod terminal;
mod trial;
mod voice;
mod workspace;
use signal_hook::{
    consts::{SIGHUP, SIGINT, SIGTERM},
    flag,
};
use std::{
    env, fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const PAGE: &str = include_str!("../public/index.html");
const HELP: &str = "ArimaOps Desk · Linux
  arimaops [--state DIR] [--dot] [--phone | --phone-decisions] [PROJECT ...]
  arimaops-desk --serve-http PORT --state DIR [PROJECT ...]
  arimaops-desk --once | --snapshot | --monitor ROOT [ROOT ...]
  arimaops --pilot [--live]
  arimaops --check | --check-desktop | --trial | --version
  arimaops --usage [copilot|codex|antigravity]   the subscription limits as JSON
Choose trusted local Git projects only. The browser test server binds to 127.0.0.1.
--once prints JSON, --snapshot prints HTML and --monitor prints a local file URL.";

fn sample(roots: &[PathBuf]) -> String {
    let projects: Vec<_> = thread::scope(|s| {
        let threads: Vec<_> = roots
            .iter()
            .map(|r| s.spawn(move || monitor::scan(r)))
            .collect();
        threads
            .into_iter()
            .map(|t| t.join().expect("scanner thread"))
            .collect()
    });
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    serde_json::json!({"at":now,"projects":projects})
        .to_string()
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}
fn page(mode: &str, json: &str) -> String {
    PAGE.replacen("data-mode=\"demo\"", &format!("data-mode=\"{mode}\""), 1)
        .replacen(
            "<!--ARIMA_SEED-->",
            &format!("<script type=\"application/json\" id=\"initial\">{json}</script>"),
            1,
        )
}
fn publish(dir: &Path, state: &str) -> std::io::Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    write!(file, "window.arimaUpdate({state});")?;
    file.persist(dir.join("monitor.js"))?;
    Ok(())
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1).peekable();
    let mode = match args.peek().and_then(|s| s.to_str()) {
        Some("--monitor") => {
            args.next();
            "live"
        }
        Some("--once") => {
            args.next();
            "once"
        }
        Some("--snapshot") => {
            args.next();
            "snapshot"
        }
        Some("--help" | "-h") | None => {
            println!("{HELP}");
            return Ok(());
        }
        _ => "live",
    };
    let roots = monitor::roots(args.map(PathBuf::from).collect())?;
    if mode == "once" {
        println!("{}", sample(&roots));
        return Ok(());
    }
    if mode == "snapshot" {
        println!("{}", page(mode, &sample(&roots)));
        return Ok(());
    }
    let stopped = Arc::new(AtomicBool::new(false));
    for sig in [SIGINT, SIGTERM, SIGHUP] {
        flag::register(sig, stopped.clone())?;
    }
    let temp = tempfile::Builder::new().prefix("arimaops-").tempdir()?;
    let dir = temp.path();
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    let state = sample(&roots);
    publish(dir, &state)?;
    fs::write(dir.join("index.html"), page(mode, &state))?;
    println!("file://{}/index.html", dir.display());
    std::io::stdout().flush()?;
    eprintln!(
        "Monitoring {} worktree(s). Open the URL in your local browser. Ctrl+C to stop.",
        roots.len()
    );
    while !stopped.load(Ordering::Relaxed) {
        for _ in 0..40 {
            if stopped.load(Ordering::Relaxed) {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(100));
        }
        publish(dir, &sample(&roots))?;
    }
    Ok(())
}
fn main() {
    if let Err(e) = entry() {
        eprintln!("ArimaOps: {e:#}");
        std::process::exit(1);
    }
}
fn signals() -> anyhow::Result<common::Stop> {
    let stop = common::Stop::default();
    for sig in [SIGINT, SIGTERM, SIGHUP] {
        flag::register(sig, stop.clone())?;
    }
    Ok(stop)
}
fn lock(state: &Path, dot: Option<bool>) -> anyhow::Result<Option<fs::File>> {
    use std::os::unix::fs::{FileExt, OpenOptionsExt};
    common::private(state)?;
    let mut file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .custom_flags(libc::O_NOFOLLOW)
        .mode(0o600)
        .open(state.join("desktop.lock"))?;
    let wanted = state.join("open-dot");
    if let Err(err) = file.try_lock() {
        if let std::fs::TryLockError::Error(e) = err {
            return Err(e.into());
        }
        let show = dot.ok_or_else(|| anyhow::anyhow!("This test state directory is in use."))?;
        let mut bytes = [0; 16];
        let mut target = None;
        for _ in 0..20 {
            let len = file.read_at(&mut bytes, 0)?;
            target = std::str::from_utf8(&bytes[..len])
                .ok()
                .and_then(|s| s.trim().parse::<i32>().ok())
                .filter(|pid| *pid > 1);
            if target.is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let pid = target.ok_or_else(|| anyhow::anyhow!("The other workspace is starting."))?;
        if show {
            let _ = fs::File::create_new(&wanted);
        }
        anyhow::ensure!(
            unsafe { libc::kill(pid, libc::SIGUSR2) } == 0,
            "Could not raise the existing window."
        );
        return Ok(None);
    }
    file.set_len(0)?;
    let _ = fs::remove_file(wanted);
    if dot.is_some() {
        writeln!(file, "{}", std::process::id())?;
    }
    Ok(Some(file))
}
fn entry() -> anyhow::Result<()> {
    let mut args = env::args().skip(1).peekable();
    if matches!(
        args.peek().map(String::as_str),
        Some("--once" | "--snapshot" | "--monitor" | "--help" | "-h")
    ) {
        return run().map_err(|e| anyhow::anyhow!("{e}"));
    }
    workspace::desktop_path();
    let mut port: Option<u16> = None;
    let mut roots = vec![];
    let mut phone = "";
    let mut dot = false;
    let mut state = None;
    let mut pilot = false;
    let mut live = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--version" | "-V" => {
                println!("ArimaOps Desk {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "--check-desktop" => std::process::exit(diagnostics::run()?),
            "--test-native" => return diagnostics::native(),
            "--trial" => {
                let mut proof = trial::Trial::default().run(None)?;
                proof.as_object_mut().unwrap().remove("ticket");
                println!("{}", serde_json::to_string_pretty(&proof)?);
                return Ok(());
            }
            "--check" => {
                let display = gtk::init().is_ok();
                println!("GTK, VTE and WebKitGTK available. Display connected {display}");
                for name in accounts::NAMES {
                    println!("{name} installed {}", accounts::installed(name));
                }
                return Ok(());
            }
            "--usage" => {
                // For D and other local tools: the same limits the Usage tab reads, as JSON.
                let only = args.next().unwrap_or_default().to_lowercase();
                let system: common::Env = env::vars().collect();
                let read = |name: &str| match name {
                    "GitHub Copilot" => accounts::copilot(),
                    _ => accounts::inspect(name, &system, true),
                };
                let out = std::thread::scope(|s| {
                    let jobs: Vec<_> = [
                        ("GitHub Copilot", "copilot"),
                        ("Codex", "codex"),
                        ("Antigravity", "antigravity"),
                    ]
                    .into_iter()
                    .filter(|(_, key)| key.contains(only.as_str()))
                    .map(|(name, _)| (name, s.spawn(move || read(name))))
                    .collect();
                    jobs.into_iter()
                        .map(|(name, job)| (name.to_string(), job.join().unwrap_or_default()))
                        .collect::<serde_json::Map<_, _>>()
                });
                println!("{}", serde_json::Value::Object(out));
                return Ok(());
            }
            "--serve-http" => {
                port = Some(
                    args.next()
                        .ok_or_else(|| anyhow::anyhow!("Missing port."))?
                        .parse()?,
                )
            }
            "--pilot" => pilot = true,
            "--live" => live = true,
            "--state" => {
                state =
                    Some(PathBuf::from(args.next().ok_or_else(|| {
                        anyhow::anyhow!("Missing state directory.")
                    })?))
            }
            "--dot" => dot = true,
            "--phone" => phone = "status",
            "--phone-decisions" => phone = "decisions",
            _ if arg.starts_with('-') => anyhow::bail!("Unknown option {arg}"),
            _ => roots.push(PathBuf::from(arg)),
        }
    }
    if pilot {
        return pilot::run(live);
    }
    if let Some(port) = port {
        anyhow::ensure!(port > 0, "Choose a nonzero port.");
        return http::run(
            &state.ok_or_else(|| anyhow::anyhow!("--serve-http requires --state DIR"))?,
            &roots,
            port,
            dot,
            phone,
        );
    }
    let state = state.unwrap_or_else(|| {
        env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| common::home().join(".local/state"))
            .join("arimaops-desk")
    });
    desktop::run(&state, &roots, dot, phone)
}

#[test]
fn single_instance_and_dot() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let state = dir.path();
    let raised = Arc::new(AtomicBool::new(false));
    let handler = flag::register(libc::SIGUSR2, raised.clone())?;
    let guard = lock(state, Some(false))?.unwrap();
    assert!(lock(state, None).is_err());
    assert!(lock(state, Some(true))?.is_none());
    for _ in 0..50 {
        if raised.load(Ordering::Acquire) {
            break;
        }
        thread::sleep(Duration::from_millis(2));
    }
    signal_hook::low_level::unregister(handler);
    assert!(raised.load(Ordering::Acquire));
    assert!(state.join("open-dot").exists());
    // A concurrently forked test child can briefly inherit the open file description until exec.
    guard.unlock()?;
    drop(guard);
    assert!(lock(state, None)?.is_some());
    assert!(!state.join("open-dot").exists());
    Ok(())
}
