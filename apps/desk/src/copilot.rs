//! GitHub Copilot CLI. The SDK's framed stdio protocol is only for account
//! metadata. Managed prompts use the CLI's JSON Lines mode, like the other agents.
use crate::{accounts::executable, common::*, process};
use std::io::{BufRead, BufReader};

fn environment(cmd: &mut Command, e: &Env) {
    // Do not inherit COPILOT_ALLOW_ALL, assisted approval, BYOK, plugin,
    // shell initialization, telemetry or unrelated API credentials.
    cmd.env_clear()
        .envs(e.iter().filter(|(k, _)| {
            matches!(
                k.as_str(),
                "HOME"
                    | "PATH"
                    | "USER"
                    | "LOGNAME"
                    | "LANG"
                    | "TZ"
                    | "XDG_CONFIG_HOME"
                    | "XDG_CACHE_HOME"
                    | "XDG_RUNTIME_DIR"
                    | "DBUS_SESSION_BUS_ADDRESS"
                    | "COPILOT_HOME"
                    | "COPILOT_CACHE_HOME"
                    | "GH_CONFIG_DIR"
                    | "GH_HOST"
                    | "COPILOT_GH_HOST"
                    | "COPILOT_GITHUB_TOKEN"
                    | "GH_TOKEN"
                    | "GITHUB_TOKEN"
                    | "HTTPS_PROXY"
                    | "HTTP_PROXY"
                    | "NO_PROXY"
                    | "https_proxy"
                    | "http_proxy"
                    | "no_proxy"
                    | "SSL_CERT_FILE"
                    | "SSL_CERT_DIR"
                    | "NODE_EXTRA_CA_CERTS"
            )
        }))
        .env("NO_COLOR", "1")
        .env("COPILOT_AUTO_UPDATE", "false")
        .env("COPILOT_TELEMETRY_DISABLED", "true")
        .env("COPILOT_DISABLE_LOGIN_SHELL_ENV", "1")
        .env("COPILOT_DISABLE_RESUME_AUTO_CD", "1")
        .env("USE_TGREP", "false");
}

// Keep stdin open until the response, even when the server sends notifications.
// Bound both the bytes and the lifetime, including a wedged credential helper.
pub fn rpc(e: &Env, method: &str) -> Result<V> {
    let tmp = tempfile::tempdir()?;
    let mut cmd = Command::new(executable("Copilot", e)?);
    environment(&mut cmd, e);
    cmd.current_dir(tmp.path()).args([
        "--headless",
        "--no-auto-update",
        "--stdio",
        "--disable-builtin-mcps",
    ]);
    let mut child = process::spawn(&mut cmd)?;
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    thread::spawn(move || {
        let _ = std::io::copy(&mut stderr.take(262144), &mut std::io::sink());
    });
    let (tx, rx) = std::sync::mpsc::channel();
    let message = json!({"jsonrpc":"2.0","id":1,"method":method,"params":{}}).to_string();
    thread::spawn(move || {
        let result = (|| -> Result<V> {
            write!(
                stdin,
                "Content-Length: {}\r\n\r\n{}",
                message.len(),
                message
            )?;
            let mut input = BufReader::new(stdout.take(2 << 20));
            loop {
                let mut size = None;
                loop {
                    let mut line = String::new();
                    ensure!(input.read_line(&mut line)? > 0, "No answer from Copilot.");
                    if line.trim().is_empty() {
                        break;
                    }
                    if let Some((name, value)) = line.split_once(':') {
                        if name.eq_ignore_ascii_case("Content-Length") {
                            size = Some(value.trim().parse::<usize>()?);
                        }
                    }
                }
                let size = size.context("Invalid Copilot message.")?;
                ensure!(size <= 2 << 20, "Copilot message too large.");
                let mut data = vec![0; size];
                input.read_exact(&mut data)?;
                let mut packet: V = serde_json::from_slice(&data)?;
                if packet["id"] == 1 && packet.get("method").is_none() {
                    ensure!(
                        packet.get("error").is_none() && packet.get("result").is_some(),
                        "Copilot could not read or update this account."
                    );
                    return Ok(packet["result"].take());
                }
            }
        })();
        let _ = tx.send(result);
    });
    let response = rx.recv_timeout(Duration::from_secs(15));
    process::kill(&mut child);
    response.context("Copilot did not answer.")?
}

fn directory(e: &Env, key: &str, default: PathBuf) -> PathBuf {
    e.get(key)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or(default)
}

// The npm launcher spawns the native CLI. A PID namespace also ends that
// descendant on a Desk crash. The only persistent writable mounts are the
// worktree and its own session journal, removed together on Discard.
pub fn command(e: &Env, path: &Path, task: bool) -> Result<Command> {
    let exe = executable("Copilot", e)?;
    let mut c = Command::new(
        crate::accounts::which("bwrap").context("Install Bubblewrap to run Copilot safely.")?,
    );
    environment(&mut c, e);
    let home = PathBuf::from(e.get("HOME").context("Missing account home.")?);
    let config = directory(e, "COPILOT_HOME", home.join(".copilot"));
    let cache = directory(
        e,
        "COPILOT_CACHE_HOME",
        directory(e, "XDG_CACHE_HOME", home.join(".cache")).join("copilot"),
    );
    let gh = directory(
        e,
        "GH_CONFIG_DIR",
        directory(e, "XDG_CONFIG_HOME", home.join(".config")).join("gh"),
    );
    // The CLI manages login state in config.json separately from settings,
    // skills, hooks, MCPs and approvals. Use a fixed cwd outside the host's
    // folder-trust hierarchy, also safe to use as a literal permission glob.
    c.env("HOME", "/tmp/desk")
        .env("TMPDIR", "/tmp")
        .env("XDG_CONFIG_HOME", "/tmp/desk/.config")
        .env("XDG_CACHE_HOME", "/tmp/desk/.cache")
        .env("COPILOT_HOME", "/tmp/desk/.copilot")
        .env("COPILOT_CACHE_HOME", "/tmp/desk/.cache/copilot")
        .env("GH_CONFIG_DIR", "/tmp/desk/.config/gh")
        .args([
            "--die-with-parent",
            "--unshare-pid",
            "--ro-bind",
            "/",
            "/",
            "--dev",
            "/dev",
            "--proc",
            "/proc",
            "--tmpfs",
            "/tmp",
            "--dir",
            "/tmp/desk/.copilot",
            "--ro-bind-try",
        ])
        .arg(config.join("config.json"))
        .arg("/tmp/desk/.copilot/config.json")
        .arg("--ro-bind-try")
        .arg(gh)
        .arg("/tmp/desk/.config/gh")
        .arg("--ro-bind-try")
        .arg(cache.join("pkg"))
        .arg("/tmp/desk/.cache/copilot/pkg");
    if task {
        let parent = path.parent().context("Missing private copy.")?;
        let mut journal = parent.join(".copilot-sessions");
        if journal == path {
            journal = parent.join(".copilot-sessions-2")
        }
        private(&journal)?;
        c.arg("--bind")
            .arg(&journal)
            .arg("/tmp/desk/.copilot/session-state")
            .arg("--bind")
            .arg(path)
            .arg("/tmp/project")
            .arg("--ro-bind")
            .arg(path.join(".git"))
            .arg("/tmp/project/.git");
    } else {
        c.arg("--ro-bind").arg(path).arg("/tmp/project");
    }
    // Piped stdin is prompt mode. Never put an approved draft in argv.
    c.args(["--chdir", "/tmp/project", "--"]).arg(exe).args([
        "-s",
        "--output-format",
        "json",
        "--no-auto-update",
        "--sync-session=off",
        "--no-ask-user",
        "--no-custom-instructions",
        "--disable-builtin-mcps",
        "--disallow-temp-dir",
        "--deny-tool",
        "shell",
        "url",
        "memory",
        "read(.git)",
        "read(.git/**)",
        "read(.env)",
        "read(/tmp/desk/**)",
        "write(.git)",
        "write(.git/**)",
        "write(.env)",
    ]);
    if task {
        c.args([
            "--allow-tool",
            "write(/tmp/project/**)",
            "--available-tools",
            "builtin:view",
            "builtin:glob",
            "builtin:grep",
            "builtin:rg",
            "builtin:create",
            "builtin:edit",
            "builtin:str_replace",
            "builtin:str_replace_editor",
            "builtin:apply_patch",
        ]);
    } else {
        c.args(["--deny-tool", "read", "write", "--available-tools="]);
    }
    Ok(c)
}

// Stream envelopes can contain credentials, file bodies, model reasoning,
// prompts and usage counters. Never use the whole event as a diagnostic.
#[derive(Default)]
pub struct Output {
    pub answer: String,
    pub error: String,
    result: Option<bool>,
    next_chunk: Option<u64>,
}
impl Output {
    pub fn event(&mut self, v: &V) {
        if !v["agentId"].is_null() {
            return;
        }
        let d = &v["data"];
        match s(&v["type"]) {
            "assistant.message" if self.result.is_none() => {
                // Models without phased output omit phase. A tool request or
                // commentary alone cannot stand in for a final response.
                let index = d["chunkIndex"].as_u64().unwrap_or(0);
                let count = d["chunkCount"].as_u64().unwrap_or(1);
                if index == 0 {
                    self.answer.clear();
                } else if self.next_chunk != Some(index) {
                    self.error = "Incomplete Copilot response".into();
                }
                self.next_chunk = index.checked_add(1).filter(|&i| i < count);
                if list(&d["toolRequests"]).is_empty()
                    && matches!(s(&d["phase"]), "" | "final_answer")
                {
                    self.answer.push_str(s(&d["content"]));
                } else {
                    self.answer.clear();
                }
            }
            "session.error" | "error" => {
                let mut fields = String::new();
                for value in [d, v] {
                    for k in [
                        "errorType",
                        "errorCode",
                        "providerErrorCode",
                        "providerErrorType",
                        "message",
                        "statusCode",
                    ] {
                        if let Some(item) = value.get(k) {
                            fields.push_str(&format!(" {item}"));
                        }
                    }
                }
                self.error = limit(&format!("session.error {fields}"), 65536)
            }
            "result" => {
                self.result = Some(self.result.is_none() && v["exitCode"] == 0);
            }
            _ => {}
        }
    }
    pub fn success(&self) -> bool {
        self.result == Some(true) && self.error.is_empty() && self.next_chunk.is_none()
    }
}

pub fn review(raw: &str, stderr: &str, code: i32) -> Result<String> {
    let mut response = Output::default();
    for line in raw.lines().filter(|l| !l.trim().is_empty()) {
        if let Ok(event) = serde_json::from_str::<V>(line) {
            response.event(&event);
        } else {
            bail!(
                "{}",
                crate::providers::reason("Copilot", &format!("{stderr} {line}"))
            )
        }
    }
    ensure!(
        code == 0 && response.success(),
        "{}",
        crate::providers::reason("Copilot", &format!("{} {stderr}", response.error))
    );
    Ok(response.answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verified_answer_only() {
        let events = [
            json!({"type":"user.message","data":{"content":"private"}}),
            json!({"type":"assistant.message_delta","data":{"deltaContent":"ok"}}),
            json!({"type":"assistant.message","data":{"content":"ok","model":"mai-code-2-flash","toolRequests":[],"phase":"final_answer","reasoningText":"private"}}),
            json!({"type":"assistant.turn_end","data":{"turnId":"0"}}),
            json!({"type":"session.usage_checkpoint","data":{"totalPremiumRequests":1}}),
            json!({"type":"assistant.message","agentId":"other","data":{"content":"private"}}),
        ];
        let body = events
            .iter()
            .map(V::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        let end =
            json!({"type":"result","sessionId":"sid","exitCode":0,"usage":{"premiumRequests":1}});
        let full = format!("{body}\n{end}");
        assert_eq!(review(&full, "", 0).unwrap(), "ok");
        assert!(review(&body, "", 0).is_err());
        assert!(review(&full, "", 1).is_err());
        assert!(review(&format!("{full}\n{end}"), "", 0).is_err());
        for (kind, label) in [
            ("authentication", "Login required"),
            ("quota", "Usage limit"),
            ("rate_limit", "Usage limit"),
        ] {
            let err = json!({"type":"session.error","data":{"errorType":kind,"message":"private"}});
            let e = review(&format!("{body}\n{err}\n{end}"), "", 0)
                .unwrap_err()
                .to_string();
            assert!(e.starts_with(label) && !e.contains("private"), "{e}")
        }
    }

    #[test]
    fn split_answer() {
        let a = json!({"type":"assistant.message","data":{"chunkIndex":0,"chunkCount":2,"content":"one "}});
        let b = json!({"type":"assistant.message","data":{"chunkIndex":1,"chunkCount":2,"content":"two"}});
        let end = json!({"type":"result","exitCode":0});
        assert_eq!(
            review(&format!("{a}\n{b}\n{end}"), "", 0).unwrap(),
            "one two"
        );
        assert!(review(&format!("{a}\n{end}"), "", 0).is_err());
    }

    #[test]
    fn safe_diagnostics() {
        for (msg, expected) in [
            ("No remaining quota for premium requests", "Usage limit"),
            ("No authentication information found.", "Login required"),
            ("model is not available", "This model"),
            (
                "bwrap: Operation not permitted",
                "Copilot could not start safely",
            ),
        ] {
            assert!(review("", msg, 1)
                .unwrap_err()
                .to_string()
                .starts_with(expected));
        }
    }
}
