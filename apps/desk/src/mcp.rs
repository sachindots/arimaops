//! One explicitly approved operation per MCP session. Never dispatch server requests.
use crate::{common::*, process};
use std::{
    io::{BufRead, BufReader},
    process::Child,
    sync::mpsc,
};
const VERSION: &str = "2025-06-18";
const MAX: usize = 1024 * 1024;
pub struct Operation {
    server: Server,
    method: &'static str,
    params: V,
    pub detail: String,
}
enum Server {
    Local(String, Vec<String>),
    Web(String, String),
}
impl Operation {
    pub fn prepare(q: &V) -> Result<Self> {
        let target = s(&q["target"]);
        ensure!(
            target.len() <= 2048 && !target.chars().any(char::is_control),
            "Invalid server address."
        );
        let (server, destination) = if q["transport"] == "https" {
            let url = url::Url::parse(target)?;
            ensure!(
                url.scheme() == "https"
                    && url.has_host()
                    && url.username().is_empty()
                    && url.password().is_none()
                    && url.query().is_none()
                    && url.fragment().is_none(),
                "Use an HTTPS URL without credentials, query or fragment."
            );
            let token = s(&q["bearer"]);
            ensure!(
                token.len() <= 4096
                    && token
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"-._~+/=".contains(&c)),
                "Invalid bearer token."
            );
            (
                Server::Web(url.to_string(), token.into()),
                format!(
                    "HTTPS · {url}\n{}",
                    if token.is_empty() {
                        "No token"
                    } else {
                        "Includes the bearer token entered for this server"
                    }
                ),
            )
        } else {
            ensure!(
                q["transport"] == "stdio"
                    && Path::new(target).is_absolute()
                    && Path::new(target).is_file(),
                "Choose an absolute path to an installed MCP executable."
            );
            let args: Vec<String> = serde_json::from_value(q["args"].clone())
                .context("Arguments must be a JSON list of strings.")?;
            ensure!(
                args.len() <= 40 && q["args"].to_string().len() < 4096,
                "Server arguments too long."
            );
            (Server::Local(target.into(),args),format!("Local program · {target}\nArguments · {}\nThis runs with your user permissions, including access to files and the network. Only approve trusted programs.",q["args"]))
        };
        let (method, params) = if q["tool"].is_null() {
            ("tools/list", json!({}))
        } else {
            let tool = s(&q["tool"]);
            ensure!(
                !tool.trim().is_empty() && tool.len() <= 256 && q["arguments"].is_object(),
                "Select a tool and enter a JSON object."
            );
            (
                "tools/call",
                json!({"name":tool,"arguments":q["arguments"]}),
            )
        };
        ensure!(
            params.to_string().len() <= 16000,
            "Tool arguments exceed 16 KB."
        );
        let detail=format!("{destination}\n\nInitialize a new MCP session and run {method} once.\n{params}\n\nA tool may change data. Its output stays in preview until added to a draft.");
        Ok(Self {
            server,
            method,
            params,
            detail,
        })
    }
    pub fn execute(self) -> Result<V> {
        let mut channel = match self.server {
            Server::Local(exe, args) => Channel::Local(Local::open(exe, args)?),
            Server::Web(url, token) => Channel::Web {
                url,
                token,
                session: String::new(),
                version: VERSION.into(),
            },
        };
        let init=channel.rpc("initialize",json!({"protocolVersion":VERSION,"clientInfo":{"name":"ArimaOps","version":env!("CARGO_PKG_VERSION")},"capabilities":{}}),Some(1))?;
        let protocol = s(&init["protocolVersion"]);
        ensure!(
            matches!(
                protocol,
                "2024-11-05" | "2025-03-26" | VERSION | "2025-11-25"
            ),
            "Unsupported MCP protocol version."
        );
        if let Channel::Web { version, .. } = &mut channel {
            *version = protocol.to_owned()
        }
        channel.rpc("notifications/initialized", json!({}), None)?;
        let result = channel.rpc(self.method, self.params, Some(2))?;
        if self.method == "tools/list" {
            let tools = result["tools"].as_array().context("Missing tool list.")?;
            ensure!(
                tools.len() <= 1000
                    && tools.iter().all(|t| {
                        let name = s(&t["name"]);
                        !name.is_empty()
                            && name.len() <= 256
                            && !name.chars().any(char::is_control)
                            && (t["description"].is_null() || t["description"].is_string())
                    }),
                "Invalid tool metadata."
            );
            return Ok(json!({"tools":result["tools"],"more":!result["nextCursor"].is_null()}));
        }
        let mut parts: Vec<String> = list(&result["content"])
            .iter()
            .filter(|x| x["type"] == "text")
            .map(|x| s(&x["text"]).into())
            .collect();
        if parts.is_empty() && !result["structuredContent"].is_null() {
            parts.push(serde_json::to_string_pretty(&result["structuredContent"])?)
        }
        let text = parts.join("\n");
        ensure!(
            result["isError"] != true,
            "Tool reported an error. {}",
            limit(&text, 500)
        );
        ensure!(
            !text.trim().is_empty(),
            "Tool returned no text or structured content."
        );
        Ok(json!({"text":limit(&text,60000),"truncated":text.chars().count()>60000}))
    }
}

struct Local {
    child: Child,
    reader: mpsc::Receiver<Vec<u8>>,
    _cwd: tempfile::TempDir,
}
impl Drop for Local {
    fn drop(&mut self) {
        process::kill(&mut self.child)
    }
}
impl Local {
    fn open(exe: String, args: Vec<String>) -> Result<Self> {
        let cwd = tempfile::tempdir()?;
        let mut cmd = Command::new(exe);
        cmd.env_clear()
            .env("PATH", "/usr/local/bin:/usr/bin:/bin")
            .env("HOME", home())
            .env("LANG", "C.UTF-8")
            .current_dir(cwd.path())
            .args(args);
        let mut child = process::spawn(&mut cmd)?;
        let out = child.stdout.take().unwrap();
        let mut err = child.stderr.take().unwrap();
        thread::spawn(move || {
            let _ = std::io::copy(&mut err, &mut std::io::sink());
        });
        let (tx, reader) = mpsc::sync_channel(4);
        thread::spawn(move || {
            let mut lines = BufReader::new(out.take((MAX + 1) as u64)).split(b'\n');
            while let Some(Ok(line)) = lines.next() {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            reader,
            _cwd: cwd,
        })
    }
    fn send(&mut self, body: &V, id: Option<u64>) -> Result<V> {
        let mut pipe = self.child.stdin.take().context("MCP input closed.")?;
        let line = format!("{body}\n");
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let status = pipe.write_all(line.as_bytes());
            let _ = tx.send((status, pipe));
        });
        let (status, pipe) = rx.recv_timeout(Duration::from_secs(5))?;
        status?;
        self.child.stdin = Some(pipe);
        let Some(id) = id else { return Ok(V::Null) };
        let start = Instant::now();
        for _ in 0..100 {
            let line = self
                .reader
                .recv_timeout(Duration::from_secs(30).saturating_sub(start.elapsed()))
                .context("MCP server stopped or timed out.")?;
            let value: V = serde_json::from_slice(&line)
                .context("Expected newline-delimited JSON from MCP.")?;
            if value["id"] == id && value["method"].is_null() {
                return Ok(value);
            }
        }
        bail!("Too many MCP messages.")
    }
}
enum Channel {
    Local(Local),
    Web {
        url: String,
        token: String,
        session: String,
        version: String,
    },
}
fn web_response(raw: &[u8], session: &mut String, id: Option<u64>) -> Result<V> {
    let raw = std::str::from_utf8(raw)?;
    let (headers, body) = raw
        .split_once("\r\n\r\n")
        .context("Invalid MCP HTTP response.")?;
    let status = headers.split_whitespace().nth(1).unwrap_or("");
    ensure!(
        matches!(status, "200" | "202" | "204"),
        "MCP returned HTTP {status}. Check the endpoint and credentials."
    );
    for line in headers.lines() {
        if let Some((key, value)) = line.split_once(':') {
            if key.eq_ignore_ascii_case("mcp-session-id") {
                let value = value.trim();
                ensure!(
                    value.len() <= 1024 && value.bytes().all(|c| c.is_ascii_graphic()),
                    "Bad MCP session ID."
                );
                *session = value.into();
            }
        }
    }
    let Some(id) = id else { return Ok(V::Null) };
    if let Ok(value) = serde_json::from_str::<V>(body) {
        return Ok(value);
    }
    for event in body.replace("\r\n", "\n").split("\n\n") {
        let data = event
            .lines()
            .filter_map(|l| l.strip_prefix("data:"))
            .collect::<Vec<_>>()
            .join("\n");
        if let Ok(v) = serde_json::from_str::<V>(&data) {
            if v["id"] == id && v["method"].is_null() {
                return Ok(v);
            }
        }
    }
    bail!("No matching JSON or event stream response.")
}
impl Channel {
    fn rpc(&mut self, method: &str, params: V, id: Option<u64>) -> Result<V> {
        let mut msg = json!({"jsonrpc":"2.0","method":method,"params":params});
        if let Some(n) = id {
            msg["id"] = json!(n)
        }
        let reply = match self {
            Self::Local(c) => c.send(&msg, id)?,
            Self::Web {
                url,
                token,
                session,
                version,
            } => {
                let mut cmd = Command::new("/usr/bin/curl");
                cmd.env_clear().args([
                    "--disable",
                    "--globoff",
                    "--proto",
                    "=https",
                    "--silent",
                    "--show-error",
                    "--max-time",
                    "30",
                    "--include",
                    "--header",
                    "@-",
                    "--header",
                    "Content-Type: application/json",
                    "--header",
                    "Accept: application/json, text/event-stream",
                ]);
                let mut headers = String::new();
                if !token.is_empty() {
                    headers.push_str(&format!("Authorization: Bearer {token}\n"))
                }
                if method != "initialize" {
                    headers.push_str(&format!("MCP-Protocol-Version: {version}\n"))
                }
                if !session.is_empty() {
                    headers.push_str(&format!("Mcp-Session-Id: {session}\n"))
                }
                let mut file = tempfile::NamedTempFile::new()?;
                serde_json::to_writer(&mut file, &msg)?;
                cmd.arg("--data-binary")
                    .arg(format!("@{}", file.path().display()))
                    .arg("--url")
                    .arg(url.as_str());
                let (code, out, _) = process::capture(&mut cmd, headers.as_bytes(), 32, MAX)?;
                ensure!(code == 0, "MCP HTTPS connection failed (curl {code}).");
                web_response(&out, session, id)?
            }
        };
        if let Some(id) = id {
            ensure!(
                reply["jsonrpc"] == "2.0" && reply["id"] == id && reply["method"].is_null(),
                "Unexpected MCP response."
            );
            ensure!(
                reply["error"].is_null(),
                "MCP error · {}",
                limit(s(&reply["error"]["message"]), 400)
            );
            ensure!(reply["result"].is_object(), "Malformed MCP result.");
        }
        Ok(reply["result"].clone())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn web_session_and_sse() -> Result<()> {
        let mut sid = String::new();
        let v=web_response(b"HTTP/2 200\r\nMcp-Session-Id: ab12\r\n\r\ndata: {\"id\":2,\"result\":{\"tools\":[]}}\n\n",&mut sid,Some(2))?;
        assert_eq!(sid, "ab12");
        assert_eq!(v["id"], 2);
        assert!(web_response(b"HTTP/2 302\r\n\r\n", &mut sid, None).is_err());
        for target in [
            "http://localhost",
            "https://a:b@example.org",
            "file:///path",
            "https://example.org?secret=1",
        ] {
            assert!(Operation::prepare(&json!({"target":target,"transport":"https"})).is_err());
        }
        Ok(())
    }
}
