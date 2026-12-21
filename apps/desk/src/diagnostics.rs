//! Source-tree diagnostics use disposable data. The report excludes child output and paths.
use crate::{bridge, common::*, process, terminal};
use gtk::{glib, prelude::*};
use javascriptcore::ValueExt;
use std::{cell::RefCell, rc::Rc};
use webkit2gtk::{UserContentManager, UserContentManagerExt, WebContext, WebView, WebViewExt};

pub fn native() -> Result<()> {
    gtk::init().map_err(|_| anyhow!("No graphical session."))?;
    let dir = tempfile::tempdir()?;
    let ready = Stop::default();
    let flag = ready.clone();
    let manager = UserContentManager::new();
    manager.connect_script_message_received(Some("desk"), move |_, result| {
        if let Some(value) = result.js_value() {
            if serde_json::from_str::<V>(&value.to_str()).is_ok_and(|v| v["type"] == "ready") {
                flag.store(true, Ordering::Release)
            }
        }
    });
    ensure!(
        manager.register_script_message_handler("desk"),
        "Bridge unavailable."
    );
    let web = WebView::builder()
        .web_context(&WebContext::new_ephemeral())
        .user_content_manager(&manager)
        .build();
    let term = terminal::open(&bridge::Terminal {
        id: "test".into(),
        key: "research_desk".into(),
        title: "Shell".into(),
        dir: dir.path().into(),
        argv: vec![
            "/bin/sh".into(),
            "-c".into(),
            "test -t 0 && printf ready > terminal".into(),
        ],
        env: Env::new(),
        auth: false,
    })?;
    let win = gtk::Window::new(gtk::WindowType::Toplevel);
    let pane = gtk::Paned::new(gtk::Orientation::Vertical);
    win.set_default_size(1100, 780);
    pane.pack1(&web, true, false);
    pane.pack2(&term, false, false);
    win.add(&pane);
    win.show_all();
    web.load_html(&bridge::html(&json!({"at":now(),"projects":[],"providers":[],"workspaceControls":true,"notebooks":{"research_desk":{"title":"Device check"}}})),None);
    let started = Instant::now();
    let done = || {
        ready.load(Ordering::Acquire)
            && fs::read(dir.path().join("terminal")).is_ok_and(|v| v == b"ready")
    };
    while !done() && started.elapsed() < Duration::from_secs(18) {
        glib::MainContext::default().iteration(false);
        thread::sleep(Duration::from_millis(4));
    }
    win.close();
    ensure!(done(), "WebKit or VTE did not report ready.");
    task_page(dir.path())
}
/// A task's page opens in the preview window with its linked stylesheet applied.
fn task_page(dir: &Path) -> Result<()> {
    let copy = dir.join("work/run1/site");
    fs::create_dir_all(copy.join("styles"))?;
    fs::write(
        copy.join("index.html"),
        "<link rel=stylesheet href=styles/main.css><p>Page</p>",
    )?;
    fs::write(copy.join("styles/main.css"), "body{color:rgb(1, 2, 3)}")?;
    let (root, path) = crate::runs::page(dir, "run1", "index.html")?;
    let (url, inside) = crate::desktop::page_urls(&root, &path)?;
    let (win, view) = crate::desktop::preview(None, &url, move |u| u.starts_with(&inside));
    let color = Rc::new(RefCell::new(String::new()));
    let started = Instant::now();
    while color.borrow().as_str() != "rgb(1, 2, 3)" && started.elapsed() < Duration::from_secs(10) {
        let out = color.clone();
        view.evaluate_javascript(
            "getComputedStyle(document.body).color",
            None,
            None,
            None::<&gtk::gio::Cancellable>,
            move |r| *out.borrow_mut() = r.map(|v| v.to_str().to_string()).unwrap_or_default(),
        );
        for _ in 0..50 {
            glib::MainContext::default().iteration(false);
            thread::sleep(Duration::from_millis(4));
        }
    }
    win.close();
    ensure!(
        color.borrow().as_str() == "rgb(1, 2, 3)",
        "The task preview did not load its stylesheet."
    );
    Ok(())
}

pub fn run() -> Result<i32> {
    ensure!(
        unsafe { libc::getuid() } != 0,
        "Run as a regular desktop user."
    );
    ensure!(
        Path::new("tests/interactive.cjs").is_file() && Path::new("Cargo.toml").is_file(),
        "Run in the ArimaOps source directory."
    );
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let sockets = std::os::unix::net::UnixListener::bind(dir.join("probe.sock")).is_ok();
    let loopback = std::net::TcpListener::bind(("127.0.0.1", 0)).is_ok();
    let mut rows = vec![];
    let exe = env::current_exe()?;
    let mut status = 0;
    for (name, cmd, needs_socket, timeout) in [
        (
            "Approval, storage and task copies",
            Command::new("cargo").args(["test", "--offline"]),
            false,
            300,
        ),
        (
            "Desktop controls",
            Command::new("node").arg("check-agents.cjs"),
            false,
            90,
        ),
        (
            "Interactive replies",
            Command::new("node").arg("tests/interactive.cjs"),
            false,
            60,
        ),
        (
            "GTK, WebKit and VTE",
            Command::new(exe).arg("--test-native"),
            true,
            30,
        ),
        (
            "Playwright desktop integration",
            Command::new("node").arg("tests/integration.cjs"),
            true,
            150,
        ),
        (
            "Playwright phone",
            Command::new("node").arg("tests/phone.cjs"),
            true,
            90,
        ),
        (
            "Playwright browser layouts",
            Command::new("node").arg("tests/playwright.cjs"),
            true,
            600,
        ),
    ] {
        cmd.env("XDG_STATE_HOME", dir.join("state"))
            .env("XDG_CACHE_HOME", dir.join("cache"))
            .env("XDG_CONFIG_HOME", dir.join("config"))
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env("TMPDIR", dir)
            .env("CARGO_NET_OFFLINE", "true");
        let needs_http = matches!(name, "Playwright phone" | "Playwright desktop integration");
        let (result, detail) = if needs_http && !loopback {
            ("blocked", "Local HTTP listener unavailable.".to_string())
        } else if needs_socket && !sockets {
            ("blocked", "Unix sockets unavailable.".to_string())
        } else {
            match process::capture(cmd, &[], timeout, 4 << 20) {
                Ok((0, _, _)) => ("passed", String::new()),
                Ok((code, out, err)) => {
                    let log = format!("{}{}", utf8(&out), utf8(&err));
                    eprintln!(
                        "{}",
                        &log[log.ceil_char_boundary(log.len().saturating_sub(2600))..]
                    );
                    if log.contains("No graphical session.") {
                        ("blocked", "Display unavailable.".into())
                    } else {
                        ("failed", format!("Exit {code}. See terminal output."))
                    }
                }
                Err(e) => ("blocked", e.to_string()),
            }
        };
        println!("{name} · {result} {detail}");
        if result == "failed" {
            status = 1
        } else if result == "blocked" && status == 0 {
            status = 2
        }
        rows.push(json!({"check":name,"status":result,"detail":detail}));
    }
    let mut report = tempfile::NamedTempFile::new_in(".")?;
    serde_json::to_writer_pretty(
        &mut report,
        &json!({"version":env!("CARGO_PKG_VERSION"),"time":chrono::Utc::now().to_rfc3339(),"unixSockets":sockets,"loopback":loopback,"checks":rows}),
    )?;
    writeln!(report)?;
    report.persist("desktop-check.json")?;
    Ok(status)
}
