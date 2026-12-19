//! Screen tools are owned by the native window. No HTTP, agent or phone routes.
use crate::{accounts, common::*, process};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{
    io::{BufRead, BufReader},
    process::{Child, Stdio},
    sync::mpsc,
};

const MAX: usize = 16 * 1024 * 1024;
const MODEL: &str = "gemini-4-neon-low";
const KEYRING: [&str; 4] = ["service", "d-assistant", "key", "gemini"];

fn helper() -> PathBuf {
    if let Ok(exe) = env::current_exe() {
        let bundled = exe.with_file_name("arimaops-hands");
        if bundled.is_file() {
            return bundled;
        }
    }
    let build = home().join(".cache/arima-build/target-d2/release");
    let hands = build.join("arimaops-hands");
    if hands.is_file() {
        hands
    } else {
        build.join("d-bar")
    }
}
fn dive() -> PathBuf {
    home().join(".local/bin/deskdive")
}
fn agy() -> PathBuf {
    home().join(".local/bin/agy")
}
fn wayland() -> bool {
    env::var_os("WAYLAND_DISPLAY").is_some()
        || env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland")
}

pub fn has_live_key() -> bool {
    if env::var("GEMINI_API_KEY").is_ok_and(|v| !v.trim().is_empty()) {
        return true;
    }
    Command::new("secret-tool")
        .arg("lookup")
        .args(KEYRING)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .is_some_and(|o| !String::from_utf8_lossy(&o.stdout).trim().is_empty())
}

pub fn save_live_key(secret: &str) -> Result<()> {
    let trimmed = secret.trim();
    ensure!(!trimmed.is_empty(), "Enter a Gemini API key.");
    ensure!(trimmed.len() <= 512, "Key is too long.");
    let mut child = Command::new("secret-tool")
        .args(["store", "--label=D, Gemini key"])
        .args(KEYRING)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("Install libsecret-tools to save your Gemini key in the keyring.")?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(trimmed.as_bytes())?;
    }
    let status = child.wait()?;
    ensure!(status.success(), "The keyring did not save the key.");
    Ok(())
}

fn d_avatar() -> Option<PathBuf> {
    let sibling = helper().with_file_name("d");
    [
        sibling,
        home().join(".cache/arima-build/target-d2/release/d"),
        home().join(".local/bin/d"),
    ]
    .into_iter()
    .find(|p| p.is_file())
}

pub fn avatar_command(action: &str) -> Result<()> {
    ensure!(matches!(action, "show" | "hide"), "Invalid avatar action.");
    let mut cmd = Command::new(helper());
    cmd.args(["avatar", action]);
    let status = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .context("Dot avatar helper unavailable.")?;
    ensure!(status.success(), "Could not update Dot avatar.");
    Ok(())
}

pub fn capabilities() -> V {
    let h = helper();
    let bundled_hands = h.file_name().is_some_and(|name| name == "arimaops-hands") && h.is_file();
    let has_hands = h.is_file() && agy().is_file() && accounts::which("bwrap").is_some();
    json!({
        "wayland": wayland(),
        "dive": dive().is_file(),
        "portal": h.is_file(),
        "hands": has_hands,
        "avatar": d_avatar().is_some(),
        "live": bundled_hands
            && has_hands
            && accounts::which("pw-record").is_some()
            && accounts::which("pw-play").is_some(),
        "liveKey": has_live_key(),
    })
}

fn collect(
    cmd: &mut Command,
    input: &[u8],
    stop: &Stop,
    seconds: u64,
    max: usize,
) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let code = process::pump(cmd, input, stop, seconds, |bytes, err| {
        if !err {
            ensure!(
                out.len() + bytes.len() <= max,
                "Response too large. Select a smaller area."
            );
            out.extend_from_slice(bytes);
        }
        Ok(())
    })?;
    ensure!(code == 0, "Tool closed or permission was declined.");
    Ok(out)
}

fn png(data: &[u8]) -> Result<()> {
    ensure!(
        data.len() <= MAX && data.len() >= 24 && data.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"),
        "Expected a PNG up to 16 MiB."
    );
    let (w, h) = (
        u32::from_be_bytes(data[16..20].try_into()?),
        u32::from_be_bytes(data[20..24].try_into()?),
    );
    ensure!(
        (1..=40_000_000).contains(&(u64::from(w) * u64::from(h))),
        "Select a smaller area."
    );
    Ok(())
}
pub fn save(data: &str, path: &Path) -> Result<()> {
    ensure!(data.len() <= MAX * 4 / 3 + 4, "Image is too large.");
    let bytes = STANDARD.decode(data)?;
    png(&bytes)?;
    ensure!(
        path.extension().is_some_and(|x| x == "png"),
        "Choose a new .png file."
    );
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .context("Choose a new, writable PNG filename.")?;
    file.write_all(&bytes)?;
    Ok(())
}
fn observe(stop: &Stop) -> Result<Vec<u8>> {
    // Dedicated one-shot X11 session. Never use desktop_act or a caller-provided tool.
    let request=concat!(
        "{\"id\":1,\"jsonrpc\":\"2.0\",\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-06-18\",\"clientInfo\":{\"name\":\"ArimaOps\",\"version\":\"2.3\"},\"capabilities\":{}}}\n",
        "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\",\"params\":{}}\n",
        "{\"id\":2,\"jsonrpc\":\"2.0\",\"method\":\"tools/call\",\"params\":{\"name\":\"desktop_observe\",\"arguments\":{\"max_size\":[1920,1200]}}}\n"
    );
    let mut cmd = Command::new(dive());
    let tmp = tempfile::tempdir()?;
    cmd.env_clear()
        .env("HOME", tmp.path())
        .env("PATH", "/usr/bin:/bin")
        .env(
            "DISPLAY",
            env::var_os("DISPLAY").context("No X11 display.")?,
        )
        .env(
            "XAUTHORITY",
            env::var_os("XAUTHORITY")
                .map(PathBuf::from)
                .unwrap_or_else(|| home().join(".Xauthority")),
        )
        .current_dir(tmp.path())
        .args(["--session", "x11", "mcp", "--headless"]);
    let raw = collect(&mut cmd, request.as_bytes(), stop, 18, MAX * 2)?;
    for line in raw.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
        let packet: V = serde_json::from_slice(line)?;
        if packet["id"] == 2 && packet["result"]["isError"] != true {
            let img = list(&packet["result"]["content"])
                .iter()
                .find(|x| x["type"] == "image" && x["mimeType"] == "image/png")
                .context("No DeskDive image.")?;
            return Ok(STANDARD.decode(s(&img["data"]))?);
        }
    }
    bail!("DeskDive could not capture this display. Paste a screenshot instead.")
}
pub fn capture(stop: &Stop) -> Result<V> {
    thread::sleep(Duration::from_millis(500));
    let bytes = if wayland() {
        collect(Command::new(helper()).arg("snapshot"), &[], stop, 120, MAX)
            .context("Screen picker closed. Try Print Screen and paste the image instead.")?
    } else {
        observe(stop)?
    };
    png(&bytes)?;
    Ok(json!({"image":STANDARD.encode(bytes)}))
}
fn check_limits(rows: &[V]) -> Result<f64> {
    let mut high = 0_f64;
    for key in ["Gemini · 5 hours", "Gemini · 7 days"] {
        let used = rows
            .iter()
            .filter(|r| r["label"] == key)
            .filter_map(|r| r["used"].as_f64())
            .reduce(f64::max)
            .context("Missing Gemini quota window. D cannot continue.")?;
        high = high.max(used);
    }
    ensure!(high < 80., "D stopped at the 20% Gemini reserve.");
    Ok(high)
}
fn quota(stop: &Stop) -> Result<f64> {
    let wd = tempfile::tempdir()?;
    let raw = collect(
        Command::new(agy())
            .current_dir(wd.path())
            .args(["usage", "--json"]),
        &[],
        stop,
        15,
        262144,
    )
    .context("Could not check Gemini usage. D stopped.")?;
    check_limits(&accounts::windows(
        "Antigravity",
        &serde_json::from_slice(&raw)?,
    ))
}
struct Worker(Child);
impl Drop for Worker {
    fn drop(&mut self) {
        process::kill(&mut self.0)
    }
}

pub enum Action {
    Allow(u64),
    Refuse(u64),
    Hidden(u64),
    Talk,
    Ask(String),
}

pub struct Run {
    pub stop: Stop,
    pub send: Emit,
    pub actions: mpsc::Receiver<Action>,
}
impl Run {
    // Do this only after quota polling. GTK keeps Stop available until we
    // are ready and acknowledges that it has hidden the approval surface.
    fn clear_target(&self, id: u64) -> Result<()> {
        (self.send)(json!({"dispatch":id}));
        let start = Instant::now();
        loop {
            ensure!(!self.stop.load(Ordering::Acquire), "Stopped.");
            ensure!(
                start.elapsed() < Duration::from_secs(2),
                "Could not return focus. D stopped."
            );
            match self.actions.recv_timeout(Duration::from_millis(25)) {
                Ok(Action::Hidden(seq)) if id == seq => return Ok(()),
                Err(mpsc::RecvTimeoutError::Disconnected) => bail!("Approval window closed."),
                _ => {}
            }
        }
    }

    pub fn live(&self) -> Result<V> {
        (self.send)(json!({"status":"Checking Gemini usage"}));
        let used = quota(&self.stop)?;
        (self.send)(json!({"status":format!("Starting Gemini Live · Gemini {used}% used")}));
        let tmp = tempfile::tempdir()?;
        let mut cmd = Command::new(helper());
        cmd.arg("live").current_dir(tmp.path());
        for (key, _) in env::vars_os() {
            if key.as_encoded_bytes().starts_with(b"D_") {
                cmd.env_remove(key);
            }
        }
        cmd.env("D_HANDS_MODEL", MODEL)
            .env("D_HANDS_TMP", tmp.path());
        self.live_session(&mut cmd, || quota(&self.stop))
    }

    fn live_session(&self, cmd: &mut Command, quota: impl Fn() -> Result<f64>) -> Result<V> {
        let mut child = Worker(process::spawn(cmd)?);
        let out = child.0.stdout.take().unwrap();
        let mut pipe = child.0.stdin.take().unwrap();
        let mut err = child.0.stderr.take().unwrap();
        thread::spawn(move || {
            let _ = std::io::copy(&mut err, &mut std::io::sink());
        });
        let (tx, rx) = mpsc::sync_channel(16);
        thread::spawn(move || {
            for line in BufReader::new(out.take(128 * 1024 * 1024))
                .lines()
                .map_while(std::result::Result::ok)
            {
                if line.len() > 3 * 1024 * 1024 || tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut hands_working = false;
        let mut awaiting = None;
        let mut checked = Instant::now();
        loop {
            if self.stop.load(Ordering::Acquire) {
                let _ = writeln!(pipe, "{}", json!({"do":"stop"}));
                let _ = pipe.flush();
                bail!("Stopped.");
            }
            if hands_working && checked.elapsed().as_secs() >= 30 {
                quota()?;
                checked = Instant::now();
                continue;
            }
            while let Ok(action) = self.actions.try_recv() {
                match action {
                    Action::Allow(id) if awaiting == Some(id) => {
                        self.clear_target(id)?;
                        if self.stop.load(Ordering::Acquire) {
                            let _ = writeln!(pipe, "{}", json!({"do":"stop"}));
                            let _ = pipe.flush();
                            bail!("Stopped.");
                        }
                        awaiting = None;
                        writeln!(pipe, "{}", json!({"do":"answer","yes":true,"approval":id}))?;
                        pipe.flush()?;
                    }
                    Action::Refuse(id) if awaiting == Some(id) => {
                        awaiting = None;
                        writeln!(pipe, "{}", json!({"do":"answer","yes":false,"approval":id}))?;
                        pipe.flush()?;
                    }
                    Action::Talk => {
                        writeln!(pipe, "{}", json!({"do":"talk"}))?;
                        pipe.flush()?;
                    }
                    Action::Ask(words) => {
                        writeln!(pipe, "{}", json!({"do":"ask","words":words}))?;
                        pipe.flush()?;
                    }
                    _ => {}
                }
            }
            let line = match rx.recv_timeout(Duration::from_millis(35)) {
                Ok(l) => l,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => return Ok(json!({"status":"Live session ended"})),
            };
            let Ok(msg) = serde_json::from_str::<V>(&line) else {
                continue;
            };
            if let Some(err_msg) = msg["error"].as_str() {
                bail!("{err_msg}");
            }
            if let Some(state) = msg["hands"].as_str() {
                hands_working = state == "working";
                if hands_working {
                    checked = Instant::now();
                }
                (self.send)(json!({"hands":state}));
            }
            if let Some(phase) = msg["phase"].as_str() {
                (self.send)(json!({"phase":phase}));
            }
            if let Some(status) = msg["status"].as_str() {
                (self.send)(json!({"status":limit(status, 200)}));
            }
            if let Some(you) = msg["you"].as_str() {
                (self.send)(json!({"you":limit(you, 1200)}));
            }
            if let Some(she) = msg["she"].as_str() {
                (self.send)(json!({"she":limit(she, 1200)}));
            }
            if let Some(step) = msg["step"].as_str() {
                (self.send)(json!({"step":limit(step, 300)}));
            }
            if let Some(reply) = msg["reply"].as_str() {
                hands_working = false;
                (self.send)(json!({"reply":limit(reply, 900)}));
            }
            if msg["arimaops_request"].is_object() {
                (self.send)(json!({"arimaops_request": msg["arimaops_request"]}));
            }
            if let Some(text) = msg["ask"].as_str() {
                let id = msg["approval"].as_u64().context("Missing action ID.")?;
                awaiting = Some(id);
                (self.send)(json!({
                    "status":"Review this high-risk action",
                    "approval":id,
                    "target":msg["target"],
                    "detail":format!("{text}\n{}", s(&msg["effect"])),
                }));
            } else if let Some(ok) = msg["asked"].as_bool() {
                awaiting = None;
                (self.send)(json!({
                    "status": if ok { "Approved once" } else { "Action refused" }
                }));
            } else if let Some(ok) = msg["click_sent"].as_bool() {
                (self.send)(json!({
                    "status": if ok { "Click sent to desktop" } else { "Desktop rejected the click" },
                    "released": true,
                }));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserve() {
        let rows = |n| json!([{"label":"Gemini · 7 days","used":n},{"label":"Gemini · 5 hours","used":12}]);
        assert!(check_limits(&[]).is_err());
        assert!(check_limits(list(&rows(80.))).is_err());
        assert!(check_limits(list(&rows(79.9))).is_ok());
    }

    #[test]
    fn stop_during_focus_return() {
        let (tx, actions) = mpsc::channel();
        let stop = Stop::default();
        let flag = stop.clone();
        let run = Run {
            stop,
            actions,
            send: Arc::new(move |e| {
                assert_eq!(e["dispatch"], 13);
                flag.store(true, Ordering::Release);
                tx.send(Action::Hidden(13)).unwrap();
            }),
        };
        assert_eq!(run.clear_target(13).unwrap_err().to_string(), "Stopped.");
    }

    #[test]
    fn live_handshake_and_events() {
        let (tx, rx) = mpsc::channel();
        let seen = Arc::new(std::sync::Mutex::new(Vec::<V>::new()));
        let log = seen.clone();
        let run = Run {
            stop: Stop::default(),
            send: Arc::new(move |v| {
                if v["approval"] == 12 {
                    tx.send(Action::Allow(3)).unwrap();
                    tx.send(Action::Allow(12)).unwrap();
                } else if v["dispatch"] == 12 {
                    tx.send(Action::Hidden(3)).unwrap();
                    tx.send(Action::Hidden(12)).unwrap();
                }
                log.lock().unwrap().push(v);
            }),
            actions: rx,
        };
        let mut c = Command::new("sh");
        c.args([
            "-c",
            r#"echo '{"phase":"listening"}'
echo '{"you":"Open Chrome"}'
echo '{"hands":"working"}'
echo '{"step":"Press Chrome"}'
echo '{"ask":"Delete file","effect":"deletes","approval":12}'
read -r answer
case "$answer" in *'"approval":12,'*) echo '{"asked":true}'; echo '{"reply":"Done."}'; echo '{"she":"All done."}';; *) exit 1;; esac"#,
        ]);
        let res = run.live_session(&mut c, || Ok(0.)).unwrap();
        assert_eq!(res["status"], "Live session ended");
        let events = seen.lock().unwrap();
        assert!(events.iter().any(|e| e["phase"] == "listening"));
        assert!(events.iter().any(|e| e["you"] == "Open Chrome"));
        assert!(events.iter().any(|e| e["step"] == "Press Chrome"));
        assert!(events.iter().any(|e| e["reply"] == "Done."));
        assert!(events.iter().any(|e| e["she"] == "All done."));
    }

    #[test]
    fn stop_before_approval_cancels_even_a_queued_answer() {
        let (tx, actions) = mpsc::channel();
        let stop = Stop::default();
        let flag = stop.clone();
        let run = Run {
            stop: stop.clone(),
            actions,
            send: Arc::new(move |event| {
                if event["approval"] == 17 {
                    flag.store(true, Ordering::Release);
                    tx.send(Action::Allow(17)).unwrap();
                }
            }),
        };
        let tmp = tempfile::tempdir().unwrap();
        let marker = tmp.path().join("unexpected-answer");
        let mut cmd = Command::new("sh");
        cmd.current_dir(tmp.path()).args([
            "-c",
            r#"echo '{"hands":"working"}'
echo '{"ask":"delete","approval":17}'
if read -r reply; then
  case "$reply" in *'"yes":true'*) touch unexpected-answer;; esac
fi"#,
        ]);
        let err = run.live_session(&mut cmd, || Ok(0.)).unwrap_err();
        assert!(stop.load(Ordering::Acquire));
        assert_eq!(err.to_string(), "Stopped.");
        assert!(!marker.exists());
    }
}
