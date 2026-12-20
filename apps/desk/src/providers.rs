use crate::{accounts::*, common::*, copilot, process};
use regex::Regex;
use std::sync::LazyLock;
pub fn plain(t: &str) -> String {
    static CODES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\x1b\[[0-?]*[ -/]*[@-~]|\x1b\][^\x07\x1b]{0,4096}(?:\x07|\x1b\\)|\x1b[@-Z\\-_]|[\x00-\x08\x0b-\x1f\x7f]").unwrap()
    });
    CODES.replace_all(&t.replace("\r\n", "\n"), "").into_owned()
}
pub fn reason(n: &str, t: &str) -> &'static str {
    let msg = t.to_lowercase();
    let test = |pat: &str| Regex::new(pat).unwrap().is_match(&msg);
    if n == "Copilot" {
        if test(
            r"\bquota\b|quota_exceeded|premium[ _]requests?|ai.credit.*(exhaust|limit|exceed)|\b402\b|rate.limit|\b429\b",
        ) {
            return "Usage limit reported. Check this subscription before retrying.";
        }
        if test(
            r"authentication|no_account|not authenticated|not signed in|copilot login|invalid token|bad credentials|\b401\b",
        ) {
            return "Login required according to the CLI. Check connectivity and account access.";
        }
        if test(r"authorization|\b403\b|access denied|copilot subscription") {
            return "Copilot access is not available. Check this GitHub account and its plan.";
        }
        if test(r"\bpolicy\b|policy_violation") {
            return "Copilot blocked this request. Check your organization’s policies.";
        }
        if test(r"context_limit|context.length") {
            return "This Copilot session is too long. Start a new task or shorten the prompt.";
        }
        if test(r"\bcapacity\b|capacity_unavailable") {
            return "Copilot is at capacity. Try again later or choose another model.";
        }
        if test(r"bwrap:") {
            return "Copilot could not start safely. Check the Bubblewrap installation and permissions.";
        }
    }
    if matches!(n, "Codex" | "Copilot")
        && test(
            r"model.{0,180}(not (available|supported|found|allowed)|unavailable|does not exist|cannot be used)|(unsupported|unknown|invalid) model|model_not_found|access to (the |this )?model",
        )
    {
        if n == "Copilot" {
            return "This model is not available to this Copilot version or account. Choose another model.";
        }
        return "This model is not available to this Codex version or account. Choose another model.";
    }
    for(pat,label)in[
(r"rate.limit|too many requests|usage limit|quota exceeded|exceeded your.*quota|hit your (\S+ )?limit|\b429\b","Usage limit reported. Check this subscription before retrying."),
(r"not logged in|authentication failed|login required|unauthorized|invalid api key|\b401\b|please run /login","Login required according to the CLI. Check connectivity and account access."),
("unknown (option|argument|flag|feature)|unexpected argument|invalid (option|flag)|unrecognized (option|argument)","CLI options rejected. Check the installed version before trying again."),
("eai_again|enotfound|econn|etimedout|network|resolve host|name resolution|fetch failed|connection (error|failed|refused)|could not connect|dns|offline","Provider unreachable. Check connectivity and DNS. Nothing was retried."),
("permission denied|read-only file system|operation not permitted|eacces|eperm|erofs","CLI access blocked. Check local file and runtime permissions."),
("api error","Provider API error. Check service availability and account access before retrying.")]{if test(pat){return label}}
    "The agent stopped without completing the task."
}
fn features(exe: &Path, e: &Env) -> HashSet<String> {
    type FeatureCache = HashMap<(PathBuf, i64, i64, u64), HashSet<String>>;
    static CACHE: LazyLock<Mutex<FeatureCache>> = LazyLock::new(Default::default);
    let Ok(m) = exe.metadata() else {
        return HashSet::new();
    };
    let key = (exe.to_owned(), m.mtime(), m.mtime_nsec(), m.len());
    let mut cache = CACHE.lock().unwrap();
    cache
        .entry(key)
        .or_insert_with(|| {
            let Ok(tmp) = tempfile::tempdir() else {
                return HashSet::new();
            };
            let Ok((0, data, _)) = process::capture(
                Command::new(exe)
                    .current_dir(tmp.path())
                    .env_clear()
                    .envs(e)
                    .args(["features", "list"]),
                &[],
                4,
                262144,
            ) else {
                return HashSet::new();
            };
            let re = Regex::new(r"^([a-z][a-z0-9_]{0,80})\s+(.+?)\s+(true|false)$").unwrap();
            utf8(&data)
                .lines()
                .take(2000)
                .filter_map(|l| re.captures(l.trim()))
                .filter(|c| &c[2] != "removed")
                .map(|c| c[1].to_string())
                .collect()
        })
        .clone()
}
fn codex(cmd: &mut Command, e: &Env, task: bool) {
    let set = features(Path::new(cmd.get_program()), e);
    cmd.args([
        "-c",
        "web_search=\"disabled\"",
        "-c",
        "analytics.enabled=false",
    ]);
    const DEFAULTS: &[&str] = &[
        "hooks",
        "apps",
        "plugins",
        "shell_tool",
        "unified_exec",
        "multi_agent",
        "memories",
    ];
    const OPTIONAL: &[&str] = &[
        "browser_use",
        "browser_use_external",
        "browser_use_full_cdp_access",
        "computer_use",
        "in_app_browser",
        "in_app_local_automation",
        "image_generation",
        "view_image",
        "remote_plugin",
        "plugin_sharing",
        "skill_mcp_dependency_install",
        "tool_suggest",
        "workspace_dependencies",
        "worktrees",
        "daemon_auto_start",
        "unbounded_connection_retries",
    ];
    for &name in DEFAULTS.iter().chain(OPTIONAL) {
        let supported = if set.is_empty() {
            DEFAULTS.contains(&name)
        } else {
            set.contains(name)
        };
        if supported && !(task && matches!(name, "shell_tool" | "unified_exec")) {
            cmd.args(["--disable", name]);
        }
    }
}
pub fn command(
    n: &str,
    e: &Env,
    m: &str,
    effort: &str,
    session: Option<&str>,
    path: &Path,
    plan: bool,
) -> Result<Command> {
    let task = session.is_some();
    // Planning reads the project and changes nothing; Copilot's CLI has no read-only mode to rely on.
    ensure!(
        !plan || task && n != "Copilot",
        "Copilot can't plan. Choose Claude, Codex or Antigravity for Plan first."
    );
    let sandbox = if plan { "read-only" } else { "workspace-write" };
    let sid = session.unwrap_or("");
    model(m)?;
    ensure!(
        effort.len() <= 24
            && effort
                .bytes()
                .all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || b"_-".contains(&x)),
        "Choose a supported effort."
    );
    let mut c = if n == "Copilot" {
        copilot::command(e, path, task)?
    } else {
        let mut cmd = Command::new(executable(n, e)?);
        cmd.env_clear().envs(e);
        cmd
    };
    match n {
        "Copilot" => {}
        "Codex" => {
            c.arg("exec");
            if task {
                if !sid.is_empty() {
                    c.args(["resume", sid]);
                }
                c.args(["--json", "--ignore-user-config", "--skip-git-repo-check"]);
                if sid.is_empty() {
                    c.args(["-s", sandbox, "--color", "never"]);
                } else {
                    c.args(["-c", &format!("sandbox_mode=\"{sandbox}\"")]);
                }
            } else {
                c.args([
                    "--ignore-user-config",
                    "--ephemeral",
                    "--skip-git-repo-check",
                    "--sandbox",
                    "read-only",
                    "--color",
                    "never",
                    "-c",
                    "project_doc_max_bytes=0",
                ]);
            }
            codex(&mut c, e, task);
        }
        "Claude" => {
            c.env("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1");
            c.args(["-p", "--output-format"]);
            if task {
                c.args([
                    "stream-json",
                    "--verbose",
                    "--permission-mode",
                    if plan { "plan" } else { "acceptEdits" },
                    "--tools",
                    if plan {
                        "Read,Glob,Grep"
                    } else {
                        "Read,Edit,Write,Glob,Grep"
                    },
                ]);
            } else {
                c.args([
                    "stream-json",
                    "--verbose",
                    "--include-partial-messages",
                    "--tools",
                    "",
                    "--permission-mode",
                    "dontAsk",
                    "--no-session-persistence",
                    "--system-prompt",
                    "Answer from the supplied text only. Do not call tools or invent sources.",
                ]);
            }
            c.args([
                "--setting-sources",
                "",
                "--strict-mcp-config",
                "--disable-slash-commands",
                "--settings",
                r#"{"disableAllHooks":true,"autoMemoryEnabled":false}"#,
            ]);
        }
        "Antigravity" => {
            let settings = if plan {
                r#"{"allowNonWorkspaceAccess":false,"toolPermission":"strict","permissions":{"allow":["read_file(*)"],"deny":["write_file(*)","command(*)","mcp(*)","read_url(*)","execute_url(*)"]}}"#
            } else if task {
                r#"{"allowNonWorkspaceAccess":false,"permissions":{"allow":["command(*)"],"deny":["mcp(*)","read_url(*)","execute_url(*)"]}}"#
            } else {
                r#"{"allowNonWorkspaceAccess":false,"toolPermission":"strict","permissions":{"deny":["read_file(*)","write_file(*)","command(*)","mcp(*)","read_url(*)","execute_url(*)"]}}"#
            };
            c.args([
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
                "--mode",
                if task && !plan {
                    "accept-edits"
                } else {
                    "plan"
                },
                "--sandbox",
                "--disable-slash-commands",
                "--settings",
                settings,
            ]);
        }
        _ => bail!("Unsupported provider."),
    }
    if !m.is_empty() {
        c.args([
            if n == "Codex" && task {
                "-m"
            } else {
                "--model"
            },
            m,
        ]);
    }
    if !effort.is_empty() {
        if n == "Codex" {
            c.args(["-c", &format!("model_reasoning_effort=\"{effort}\"")]);
        } else {
            c.args([
                if n == "Copilot" {
                    "--reasoning-effort"
                } else {
                    "--effort"
                },
                effort,
            ]);
        }
    }
    if n == "Codex" {
        c.arg("-");
    } else if !sid.is_empty() {
        c.args([
            if matches!(n, "Claude" | "Copilot") {
                "--resume"
            } else {
                "--conversation"
            },
            sid,
        ]);
    }
    Ok(c)
}
pub fn prompt(n: &str, body: &str) -> String {
    if n == "Antigravity" {
        format!("{}\n", json!({"event":"user","message":{"content":body}}))
    } else {
        body.to_string()
    }
}
/// The token and cost numbers a CLI result event reports, and nothing else.
pub fn measured(v: &V) -> V {
    let u = &v["usage"];
    let cached = if u["cached_input_tokens"].is_number() {
        &u["cached_input_tokens"]
    } else {
        &u["cache_read_input_tokens"]
    };
    let mut m = json!({});
    for (k, n) in [
        ("input", &u["input_tokens"]),
        ("cached", cached),
        ("output", &u["output_tokens"]),
        ("cost", &v["total_cost_usd"]),
    ] {
        if n.as_f64().is_some_and(|x| x >= 0.) {
            m[k] = n.clone()
        }
    }
    m
}
#[derive(Default)]
struct Stream {
    reply: String,
    complete: bool,
    diagnostic: String,
    pending: HashMap<String, String>,
    parts: HashMap<String, String>,
    copilot: copilot::Output,
}
impl Stream {
    fn line(&mut self, r: &mut V, bytes: &[u8]) {
        if let Ok(event) = serde_json::from_slice(bytes) {
            self.event(r, &event)
        } else if r["provider"] == "Copilot" && !bytes.iter().all(u8::is_ascii_whitespace) {
            // Login and startup errors can precede JSON mode on stdout.
            // Keep a bounded diagnostic for classification, never a UI step.
            self.copilot.error = limit(&utf8(bytes), 65536);
            self.complete = false;
        }
    }
    fn step(&mut self, r: &mut V, kind: &str, text: &str, ok: Option<bool>, key: &V) {
        let turn = list(&r["turns"]).len().saturating_sub(1);
        let entries = r["steps"].as_array_mut().unwrap();
        let tag = key.to_string();
        let index = self
            .pending
            .get(&tag)
            .and_then(|id| entries.iter().position(|e| e["id"] == *id));
        let i = if let Some(i) = index {
            i
        } else {
            if kind.is_empty() {
                return;
            }
            if entries.len() >= 200 {
                let removed = entries.remove(0);
                self.pending.retain(|_, id| removed["id"] != *id)
            }
            let id = token();
            if ok.is_none() && !key.is_null() {
                self.pending.insert(tag.clone(), id.clone());
            }
            entries.push(json!({"turn":turn,"id":id,"kind":kind,"at":now()}));
            entries.len() - 1
        };
        if !text.is_empty() {
            entries[i]["text"] = json!(limit(&plain(text), 2000))
        }
        entries[i]["ok"] = json!(ok);
        if ok.is_some() {
            self.pending.remove(&tag);
        }
    }
    fn tool(&mut self, r: &mut V, name: &str, args: &V, ok: Option<bool>, key: &V) {
        let name = name.to_lowercase();
        let parsed = serde_json::from_str(s(args)).unwrap_or_default();
        let args = if args.is_string() { &parsed } else { args };
        let find = |keys: &[&str], fallback: &str| {
            pairs(args)
                .find(|(k, v)| keys.contains(&k.to_ascii_lowercase().as_str()) && v.is_string())
                .map(|(_, v)| s(v).to_string())
                .unwrap_or_else(|| fallback.to_owned())
        };
        let path = |fallback| {
            find(
                &[
                    "file_path",
                    "path",
                    "targetfile",
                    "absolutepath",
                    "file",
                    "target_file",
                ],
                fallback,
            )
        };
        let has = |keys: &[&str]| keys.iter().any(|k| name.contains(k));
        let (k, t) = if name == "bash" || name.contains("command") {
            let mut cmd = find(&["command", "commandline"], "a command");
            if let Some(parts) = shlex::split(&cmd) {
                if parts.len() == 3
                    && matches!(parts[0].rsplit('/').next(), Some("sh" | "bash" | "zsh"))
                    && matches!(parts[1].as_str(), "-lc" | "-c")
                {
                    cmd = parts[2].clone()
                }
            }
            ("command", format!("Ran {cmd}"))
        } else if has(&["write", "edit", "replace", "patch", "delete", "create"]) {
            ("edit", format!("Edited {}", path("a file")))
        } else if has(&["grep", "glob", "search", "find"]) {
            ("search", format!("Searched {}", path("the project")))
        } else if has(&["read", "view"]) {
            ("note", format!("Read {}", path("a file")))
        } else {
            ("note", format!("Used {name}"))
        };
        self.step(r, k, &t, ok, key)
    }
    fn copilot_event(&mut self, r: &mut V, v: &V) {
        self.copilot.event(v);
        self.complete = self.copilot.success();
        let d = &v["data"];
        let id = &d["toolCallId"];
        match s(&v["type"]) {
            "assistant.message" => {
                for item in list(&d["toolRequests"]) {
                    self.tool(
                        r,
                        s(&item["name"]),
                        &item["arguments"],
                        None,
                        &item["toolCallId"],
                    );
                }
                if !s(&d["content"]).is_empty()
                    && matches!(s(&d["phase"]), "" | "final_answer" | "commentary")
                {
                    self.step(r, "message", s(&d["content"]), Some(true), &V::Null)
                }
                let actual = s(&d["model"]);
                if !actual.is_empty() && model(actual).is_ok() {
                    if let Some(turn) = r["turns"].as_array_mut().and_then(|a| a.last_mut()) {
                        turn["actualModel"] = json!(actual)
                    }
                }
            }
            "tool.execution_start" => self.tool(r, s(&d["toolName"]), &d["arguments"], None, id),
            "tool.execution_complete" => {
                let ok = Some(d["success"] == true);
                let edits = list(&d["fileEdits"]);
                if edits.is_empty() {
                    self.step(r, "", "", ok, id)
                } else {
                    for (i, file) in edits.iter().enumerate() {
                        self.tool(r, "edit", file, ok, if i == 0 { id } else { &V::Null })
                    }
                }
            }
            _ => {}
        }
    }
    fn event(&mut self, r: &mut V, v: &V) {
        let n = s(&r["provider"]).to_owned();
        let ty = s(&v["type"]);
        if n == "Copilot" && !v["agentId"].is_null() {
            return;
        }
        let sid = match (n.as_str(), ty, s(&v["event"])) {
            ("Claude", "system" | "result", _) => s(&v["session_id"]),
            ("Copilot", "session.start", _) => s(&v["data"]["sessionId"]),
            ("Copilot", "result", _) => s(&v["sessionId"]),
            ("Codex", "thread.started", _) => s(&v["thread_id"]),
            ("Antigravity", _, "init") => s(&v["conversation_id"]),
            _ => "",
        };
        if !sid.is_empty()
            && sid.len() <= 256
            && sid.as_bytes()[0].is_ascii_alphanumeric()
            && sid
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_.:-".contains(&c))
        {
            r["_session"] = json!(sid)
        }
        match (n.as_str(), ty, s(&v["event"])) {
            ("Copilot", _, _) => self.copilot_event(r, v),
            ("Codex", "item.started" | "item.completed", _) => {
                let item = &v["item"];
                let key = item.get("id").unwrap_or(&item["type"]);
                let done = ty == "item.completed";
                let ok = done.then_some(
                    item["status"] != "failed" && item["exit_code"].as_i64().unwrap_or(0) == 0,
                );
                match s(&item["type"]) {
                    "agent_message" if done => {
                        let text = s(&item["text"]);
                        self.reply = text.into();
                        self.step(r, "message", text, Some(true), &V::Null)
                    }
                    "command_execution" => self.tool(r, "command", item, ok, key),
                    "file_change" => {
                        for (i, x) in list(&item["changes"]).iter().enumerate() {
                            self.tool(r, "edit", x, ok, &json!([key, i]))
                        }
                    }
                    _ => {}
                }
            }
            ("Codex", "turn.completed", _) => {
                self.complete = true;
                save_usage(r, v)
            }
            ("Codex", "turn.failed" | "error", _) => {
                self.complete = false;
                self.diagnostic = limit(&format!("{} {}", v["error"], v["message"]), 65536)
            }
            ("Claude", "assistant" | "user", _) => {
                for item in list(&v["message"]["content"]) {
                    match (ty, s(&item["type"])) {
                        ("assistant", "text") => {
                            let text = s(&item["text"]);
                            self.reply = text.into();
                            self.step(r, "message", text, Some(true), &V::Null)
                        }
                        ("assistant", "tool_use") => {
                            self.tool(r, s(&item["name"]), &item["input"], None, &item["id"])
                        }
                        ("user", "tool_result") => self.step(
                            r,
                            "",
                            "",
                            Some(item["is_error"] != true),
                            &item["tool_use_id"],
                        ),
                        _ => {}
                    }
                }
            }
            ("Claude", "result", _) => {
                save_usage(r, v);
                self.complete = v["is_error"] != true && v["subtype"] == "success";
                if !self.complete {
                    self.diagnostic = limit(s(&v["result"]), 65536)
                } else if !s(&v["result"]).is_empty() {
                    self.reply = s(&v["result"]).into()
                }
            }
            ("Antigravity", _, "step_update") => {
                let item = &v["step_update"];
                let key = &item["step_index"];
                match s(&item["step_type"]) {
                    "tool" => self.tool(
                        r,
                        s(&item["tool_name"]),
                        &item["tool_info"]["parameters"],
                        match s(&item["state"]) {
                            "DONE" => Some(true),
                            "ERROR" => Some(false),
                            _ => None,
                        },
                        key,
                    ),
                    "agent_response" => {
                        let part = self.parts.entry(key.to_string()).or_default();
                        part.push_str(s(&item["text_delta"]));
                        if !part.is_empty() {
                            self.reply = part.clone();
                            let summary = limit(part, 2000);
                            self.step(r, "message", &summary, None, &json!(["message", key]));
                        }
                    }
                    _ => {}
                }
            }
            ("Antigravity", _, "result") => {
                let res = &v["result"];
                self.complete = res["status"] == "SUCCESS";
                if !self.complete {
                    self.diagnostic = s(&res["status"]).into()
                } else if !s(&res["response"]).is_empty() {
                    self.reply = s(&res["response"]).into()
                }
            }
            _ => {}
        }
    }
}
fn save_usage(r: &mut V, v: &V) {
    let m = measured(v);
    if let Some(turn) = r["turns"].as_array_mut().and_then(|a| a.last_mut()) {
        if m.as_object().is_some_and(|o| !o.is_empty()) {
            turn["usage"] = m
        }
    }
}
pub fn execute(
    r: &mut V,
    path: &Path,
    e: &Env,
    body: &str,
    stop: &Stop,
    mut publish: impl FnMut(&mut V) -> Result<()>,
) -> Result<String> {
    let n = s(&r["provider"]).to_string();
    let mut cmd = command(
        &n,
        e,
        s(&r["model"]),
        s(&r["effort"]),
        Some(s(&r["_session"])),
        path,
        r["planner"] == true,
    )?;
    let mut pending = vec![];
    let mut stream = Stream::default();
    let mut count = 0;
    let mut last = Instant::now();
    let mut dirty = false;
    let code = process::pump(
        cmd.current_dir(path),
        prompt(&n, body).as_bytes(),
        stop,
        1800,
        |data, err| {
            count += data.len();
            ensure!(count <= 64 << 20, "Output limit reached.");
            if err {
                stream.diagnostic.push_str(&utf8(data));
                if stream.diagnostic.len() > 65536 {
                    stream.diagnostic =
                        utf8(&stream.diagnostic.as_bytes()[stream.diagnostic.len() - 65536..]);
                }
            } else {
                for chunk in data.split_inclusive(|&x| x == b'\n') {
                    pending.extend_from_slice(chunk);
                    ensure!(
                        pending.len() <= 4 << 20,
                        "The agent returned a line over 4 MB."
                    );
                    if chunk.ends_with(b"\n") {
                        let old = r["_session"].clone();
                        stream.line(r, &pending);
                        dirty = true;
                        if old != r["_session"] {
                            publish(r)?;
                        }
                        pending.clear()
                    }
                }
            }
            if dirty && last.elapsed().as_millis() > 160 {
                publish(r)?;
                dirty = false;
                last = Instant::now()
            }
            Ok(())
        },
    )?;
    stream.line(r, &pending);
    if n == "Copilot" {
        stream.diagnostic = format!("{} {}", stream.copilot.error, stream.diagnostic);
        stream.reply = stream.copilot.answer;
    }
    ensure!(
        code == 0 && stream.complete,
        "{}",
        reason(&n, &stream.diagnostic)
    );
    Ok(plain(&stream.reply))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn events() {
        for (n, lines) in [
            (
                "Codex",
                vec![
                    json!({"type":"thread.started","thread_id":"sid"}),
                    json!({"type":"item.completed","item":{"type":"command_execution","command":"/bin/bash -lc 'ls -a'"}}),
                    json!({"type":"turn.completed"}),
                ],
            ),
            (
                "Claude",
                vec![
                    json!({"type":"system","session_id":"sid"}),
                    json!({"type":"assistant","message":{"content":[{"type":"tool_use","name":"Write","id":"k","input":{"file_path":"a","content":"private"}}]}}),
                    json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"k"}]}}),
                    json!({"type":"result","subtype":"success"}),
                ],
            ),
            (
                "Copilot",
                vec![
                    json!({"type":"session.start","data":{"sessionId":"sid"}}),
                    json!({"type":"assistant.message","data":{"content":"","toolRequests":[{"toolCallId":"t","name":"edit","arguments":{"path":"a","new_str":"private"}}]}}),
                    json!({"type":"tool.execution_start","data":{"toolCallId":"t","toolName":"edit","arguments":{"path":"a"}}}),
                    json!({"type":"tool.execution_complete","data":{"toolCallId":"t","success":true,"result":{"content":"private"},"fileEdits":[{"path":"a","kind":"edit"}]}}),
                    json!({"type":"result","sessionId":"sid","exitCode":0}),
                ],
            ),
            (
                "Antigravity",
                vec![
                    json!({"event":"init","conversation_id":"sid"}),
                    json!({"event":"step_update","step_update":{"step_type":"tool","state":"DONE","tool_name":"run_command"}}),
                    json!({"event":"result","result":{"status":"SUCCESS"}}),
                ],
            ),
        ] {
            let mut r = json!({"provider":n,"steps":[]});
            let mut stream = Stream::default();
            for v in lines {
                stream.event(&mut r, &v)
            }
            assert!(stream.complete);
            assert_eq!(r["_session"], "sid");
            assert_eq!(list(&r["steps"]).len(), 1);
            assert_eq!(r["steps"][0]["ok"], true);
            assert!(!r.to_string().contains("private"));
        }
    }
    #[test]
    fn usage_copies_numbers_only() {
        for (n, last, want) in [
            (
                "Codex",
                json!({"type":"turn.completed","usage":{"input_tokens":78913,"cached_input_tokens":65280,"output_tokens":1099,"reasoning_output_tokens":5,"secret":"x"}}),
                json!({"input":78913,"cached":65280,"output":1099}),
            ),
            (
                "Claude",
                json!({"type":"result","subtype":"success","total_cost_usd":0.25,"usage":{"input_tokens":3,"cache_read_input_tokens":900,"output_tokens":40,"note":"private"}}),
                json!({"input":3,"cached":900,"output":40,"cost":0.25}),
            ),
            (
                "Claude",
                json!({"type":"result","subtype":"success","usage":{"input_tokens":"many"}}),
                json!(null),
            ),
        ] {
            let mut r = json!({"provider":n,"steps":[],"turns":[{"text":"t"}]});
            Stream::default().event(&mut r, &last);
            assert_eq!(r["turns"][0]["usage"], want);
            assert!(!r.to_string().contains("private") && !r.to_string().contains("secret"));
        }
    }
    #[test]
    fn redaction() {
        assert_eq!(plain("\x1b[31mHello\x1b[0m"), "Hello");
        assert!(reason("Claude", "429").contains("Usage limit"));
    }
}

#[test]
fn claude_hourly_limit_is_a_usage_limit() {
    assert_eq!(
        reason(
            "Claude",
            "You've hit your 5-hour limit · resets 4:20pm (Asia/Kolkata)"
        ),
        "Usage limit reported. Check this subscription before retrying."
    );
    assert_eq!(
        reason("Codex", "You've hit your usage limit."),
        "Usage limit reported. Check this subscription before retrying."
    );
}
