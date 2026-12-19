use crate::{common::*, copilot::rpc as copilot_rpc, process, workspace::no_links};
use regex::Regex;
pub const NAMES: [&str; 4] = ["Claude", "Codex", "Antigravity", "Copilot"];
pub fn tool(n: &str) -> Result<&'static str> {
    Ok(match n {
        "Claude" => "claude",
        "Codex" => "codex",
        "Antigravity" => "agy",
        "Copilot" => "copilot",
        _ => bail!("Choose a supported provider."),
    })
}
pub fn which(name: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .map(|d| d.join(name))
        .find(|p| p.is_file() && p.metadata().is_ok_and(|m| m.mode() & 0o111 != 0))
}
#[cfg(test)]
const BUNDLED: &str = "/nonexistent/arima-test-codex";
#[cfg(not(test))]
const BUNDLED: &str = "/usr/lib/chatgpt/resources/codex";
pub fn installed(n: &str) -> bool {
    tool(n).ok().and_then(which).is_some() || n == "Codex" && which(BUNDLED).is_some()
}
pub fn agent_env(mut env: Env) -> Env {
    env.retain(|k, _| {
        !k.starts_with("GIT_") && !matches!(k.as_str(), "PWD" | "OLDPWD" | "INIT_CWD")
    });
    for k in [
        "DISABLE_TELEMETRY",
        "DISABLE_ERROR_REPORTING",
        "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC",
        "NO_COLOR",
    ] {
        env.insert(k.into(), "1".into());
    }
    env
}
fn version(path: &Path, e: &Env) -> String {
    let Ok(tmp) = tempfile::tempdir() else {
        return String::new();
    };
    let Ok((0, buf, _)) = process::capture(
        Command::new(path)
            .current_dir(tmp.path())
            .env_clear()
            .envs(agent_env(e.clone()))
            .arg("--version"),
        &[],
        5,
        262144,
    ) else {
        return String::new();
    };
    Regex::new(r"\b\d{1,6}\.\d{1,6}\.\d{1,6}\b")
        .unwrap()
        .find(&limit(&utf8(&buf), 200))
        .map(|m| m.as_str().to_string())
        .unwrap_or_default()
}
pub fn executable(n: &str, e: &Env) -> Result<PathBuf> {
    let mut exe = which(tool(n)?);
    if n == "Codex" {
        if let Some(alt) = which(BUNDLED) {
            let rank = |p: &Path| {
                version(p, e)
                    .split('.')
                    .filter_map(|x| x.parse::<u32>().ok())
                    .collect::<Vec<_>>()
            };
            if exe.as_ref().is_none_or(|p| rank(&alt) > rank(p)) {
                exe = Some(alt)
            }
        }
    }
    exe.context("This CLI is unavailable. Check the installation.")
}
pub fn model(t: &str) -> Result<&str> {
    ensure!(
        t.is_empty()
            || t.len() <= 96
                && t.as_bytes()[0].is_ascii_alphanumeric()
                && t.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._:/-".contains(&c)),
        "Use a model ID without spaces or flags."
    );
    Ok(t)
}
pub fn login(n: &str, method: &str) -> Result<Vec<String>> {
    let args = match (n, method) {
        ("Claude", "browser") => "auth login --claudeai",
        ("Claude", "sso") => "auth login --sso",
        ("Claude", "console") => "auth login --console",
        ("Copilot", "device") => "login --device-code",
        ("Codex" | "Antigravity" | "Copilot", "browser") => "login",
        ("Codex", "device") => "login --device-auth",
        ("Antigravity", "manual") => "login --no-browser",
        _ => bail!("Choose a supported sign-in method."),
    };
    Ok(args.split_whitespace().map(String::from).collect())
}
pub struct Accounts {
    pub root: PathBuf,
    db: Connection,
    pub status: V,
    pub versions: V,
    pub copilot: V,
    pub models: V,
    pub blocked: bool,
}
impl Accounts {
    pub fn new(state: &Path) -> Result<Self> {
        let root = state.join("profiles");
        private(&root)?;
        let db = database(&root.join("profiles.sqlite3"))?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS profiles(id TEXT PRIMARY KEY,provider TEXT NOT NULL,label TEXT NOT NULL,UNIQUE(provider,label COLLATE NOCASE));
CREATE TABLE IF NOT EXISTS choices(project TEXT,provider TEXT,profile TEXT REFERENCES profiles(id),PRIMARY KEY(project,provider));
CREATE TABLE IF NOT EXISTS chat_models(project TEXT,provider TEXT,model TEXT NOT NULL,PRIMARY KEY(project,provider));
PRAGMA foreign_keys=ON;")?;
        let blocked = [libc::AF_INET, libc::AF_INET6]
            .iter()
            .all(|&family| unsafe {
                let fd = libc::socket(family, libc::SOCK_STREAM | libc::SOCK_CLOEXEC, 0);
                if fd < 0 {
                    true
                } else {
                    libc::close(fd);
                    false
                }
            });
        Ok(Self {
            db,
            root,
            status: json!({}),
            versions: json!({}),
            copilot: json!({}),
            models: V::Object(
                NAMES
                    .into_iter()
                    .map(|n| (n.into(), models(n, None)))
                    .collect(),
            ),
            blocked,
        })
    }
    fn rows(&self, sql: &str) -> Result<Vec<(String, String, String)>> {
        let mut stmt = self.db.prepare(sql)?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    pub fn profiles(&self) -> Result<Vec<(String, String, String)>> {
        let mut v: Vec<_> = NAMES
            .iter()
            .map(|&n| (n.to_owned(), "system".into(), "System".into()))
            .collect();
        v.extend(self.rows("SELECT provider,id,label FROM profiles ORDER BY rowid")?);
        Ok(v)
    }
    pub fn snapshot(&self) -> Result<V> {
        let mut data = json!({"defaults":{},"models":{},"networkBlocked":self.blocked,"versions":self.versions,"copilot":if which("gh").is_some(){self.copilot.clone()}else{V::Null}});
        for (field, sql) in [
            ("defaults", "SELECT * FROM choices"),
            ("models", "SELECT * FROM chat_models"),
        ] {
            for (k, n, v) in self.rows(sql)? {
                data[field][k][n] = json!(v)
            }
        }
        let mut rows = vec![];
        for (n, id, label) in self.profiles()? {
            let mut item = json!({"provider":n,"id":id,"label":label,"state":if installed(&n){"unchecked"}else{"missing"}});
            merge(&mut item, self.status[n][id].clone());
            rows.push(item);
        }
        data["profiles"] = json!(rows);
        Ok(data)
    }
    pub fn label(&self, n: &str, id: &str) -> Result<String> {
        tool(n)?;
        if id == "system" {
            return Ok("System".into());
        }
        self.db
            .query_row(
                "SELECT label FROM profiles WHERE provider=? AND id=?",
                [n, id],
                |r| r.get(0),
            )
            .context("Unknown account for this provider.")
    }
    pub fn validate_label(&self, n: &str, label: &str) -> Result<()> {
        tool(n)?;
        let label = label.trim();
        ensure!(
            (1..=32).contains(&label.chars().count())
                && !Regex::new(r"\p{C}").unwrap().is_match(label)
                && !self
                    .profiles()?
                    .iter()
                    .any(|(p, _, l)| p == n && l.to_lowercase() == label.to_lowercase()),
            "Use a unique name of 1 to 32 characters."
        );
        Ok(())
    }
    pub fn add(&self, n: &str, label: &str) -> Result<String> {
        self.validate_label(n, label)?;
        let label = label.trim();
        let id = token();
        let path = self.root.join(&id);
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        if n == "Codex" {
            private(&path.join(".codex"))?;
            fs::write(
                path.join(".codex/config.toml"),
                "cli_auth_credentials_store = \"file\"\n",
            )?;
        }
        self.db
            .execute("INSERT INTO profiles VALUES(?,?,?)", [&id, n, label])?;
        Ok(id)
    }
    pub fn forget(&mut self, n: &str, id: &str) -> Result<()> {
        self.label(n, id)?;
        ensure!(id != "system", "Manage System in your CLI.");
        self.db
            .execute("DELETE FROM profiles WHERE id=?", [id])
            .context("Change the projects using this account before removing it.")?;
        self.status[n][id] = V::Null;
        Ok(())
    }
    pub fn choose(&self, k: &str, n: &str, id: &str) -> Result<()> {
        self.label(n, id)?;
        if id == "system" {
            self.db
                .execute("DELETE FROM choices WHERE project=? AND provider=?", [k, n])?;
        } else {
            self.db
                .execute("INSERT OR REPLACE INTO choices VALUES(?,?,?)", [k, n, id])?;
        }
        Ok(())
    }
    pub fn set_model(&self, k: &str, n: &str, m: &str) -> Result<()> {
        tool(n)?;
        if model(m)?.is_empty() {
            self.db.execute(
                "DELETE FROM chat_models WHERE project=? AND provider=?",
                [k, n],
            )?;
        } else {
            self.db.execute(
                "INSERT OR REPLACE INTO chat_models VALUES(?,?,?)",
                [k, n, m],
            )?;
        }
        Ok(())
    }
    pub fn selected(&self, k: &str, n: &str) -> Result<String> {
        tool(n)?;
        Ok(self
            .db
            .query_row(
                "SELECT profile FROM choices WHERE project=? AND provider=?",
                [k, n],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or_else(|| "system".into()))
    }
    pub fn require(&self, n: &str, id: &str) -> Result<Env> {
        let label = self.label(n, id)?;
        let row = &self.status[n][id];
        ensure!(
            !self.blocked,
            "Network access is blocked. Start ArimaOps from Applications."
        );
        ensure!(
            row["checking"] != true && row["state"] == "signedIn",
            "{n} · {label} {}. Open Workspace settings → Accounts.",
            match s(&row["state"]) {
                "signedOut" => "is signed out",
                "keyringBlocked" => "cannot access the desktop keyring",
                "missing" => "needs the CLI installed",
                _ => "needs a login check",
            }
        );
        self.environment(n, id)
    }
    pub fn environment(&self, n: &str, id: &str) -> Result<Env> {
        self.label(n, id)?;
        let mut e: Env = env::vars().collect();
        if n == "Copilot" {
            e.insert("COPILOT_AUTO_UPDATE".into(), "false".into());
        }
        if id == "system" {
            return Ok(e);
        }
        let p = self.root.join(id);
        ensure!(
            id.len() == 24
                && id.bytes().all(|x| x.is_ascii_hexdigit())
                && p.is_dir()
                && p.canonicalize()? == p,
            "Profile directory is missing or has moved."
        );
        e.retain(|k,_|k.starts_with("LC_")||"PATH LANG LANGUAGE TERM COLORTERM USER LOGNAME SHELL DISPLAY WAYLAND_DISPLAY XAUTHORITY XDG_RUNTIME_DIR DBUS_SESSION_BUS_ADDRESS XDG_CURRENT_DESKTOP XDG_DATA_DIRS TZ SSL_CERT_FILE SSL_CERT_DIR".split_whitespace().any(|x|x==k));
        e.insert("HOME".into(), p.display().to_string());
        let mut dirs = vec![
            ("XDG_CONFIG_HOME", ".config"),
            ("XDG_CACHE_HOME", ".cache"),
            ("XDG_DATA_HOME", ".local/share"),
            ("XDG_STATE_HOME", ".local/state"),
        ];
        match n {
            "Codex" => dirs.push(("CODEX_HOME", ".codex")),
            "Copilot" => {
                dirs.push(("COPILOT_HOME", ".copilot"));
                dirs.push(("GH_CONFIG_DIR", ".config/gh"));
                e.insert("COPILOT_AUTO_UPDATE".into(), "false".into());
            }
            "Claude" => dirs.push(("CLAUDE_CONFIG_DIR", ".claude")),
            _ => {
                for flag in [
                    "AGY_CLI_FORCE_FILE_TOKEN_STORAGE",
                    "AGY_CLI_DISABLE_AUTO_UPDATE",
                ] {
                    e.insert(flag.into(), "1".into());
                }
            }
        }
        for (key, path) in dirs {
            let dir = p.join(path);
            no_links(&dir)?;
            private(&dir)?;
            e.insert(key.into(), dir.display().to_string());
        }
        Ok(e)
    }
}
fn cli(n: &str, e: &Env, args: &[&str]) -> Result<(i32, Vec<u8>, Vec<u8>)> {
    let tmp = tempfile::tempdir()?;
    let path = if n == "gh" {
        which("gh").context("Install gh.")?
    } else {
        executable(n, e)?
    };
    process::capture(
        Command::new(path)
            .env_clear()
            .envs(agent_env(e.clone()))
            .current_dir(tmp.path())
            .args(args),
        &[],
        15,
        262144,
    )
}
fn state(n: &str, code: i32, out: &[u8], err: &[u8]) -> &'static str {
    let msg = format!("{} {}", utf8(err), utf8(out)).to_lowercase();
    let has = |a: &[&str]| a.iter().any(|x| msg.contains(x));
    if code != 0
        && has(&["failed to load stored token", "keyring", "secret service"])
        && has(&[
            "operation not permitted",
            "permission denied",
            "dial unix",
            "locked",
        ])
    {
        return "keyringBlocked";
    }
    if n == "Claude" {
        match (
            code,
            serde_json::from_slice::<V>(out)
                .ok()
                .and_then(|v| v["loggedIn"].as_bool()),
        ) {
            (0, Some(true)) => "signedIn",
            (0 | 1, Some(false)) => "signedOut",
            _ => "unknown",
        }
    } else if code == 0 {
        "signedIn"
    } else if code == 1 && has(&["not logged in", "not signed in"]) {
        "signedOut"
    } else {
        "unknown"
    }
}
pub fn inspect(n: &str, e: &Env, limits: bool) -> V {
    if limits && n == "Copilot" {
        let data = copilot_rpc(e, "account.getQuota").unwrap_or_default();
        let snapshot = quota(&data);
        return json!({"checking":false,"limits":snapshot["limits"],"unlimited":snapshot["unlimited"],"updated":now()});
    }
    if limits {
        return json!({"checking":false,"limits":usage(n,e).unwrap_or_default(),"updated":now()});
    }
    if n == "Copilot" && installed(n) {
        let auth = copilot_rpc(e, "auth.getStatus").unwrap_or_default();
        let message = s(&auth["statusMessage"]).to_ascii_lowercase();
        let state = match auth["isAuthenticated"].as_bool() {
            Some(true) => "signedIn",
            _ if message.contains("keyring")
                || message.contains("keychain")
                || message.contains("secret service") =>
            {
                "keyringBlocked"
            }
            Some(false) => "signedOut",
            None => "unknown",
        };
        return json!({"state":state,"checked":now(),"checking":false,
            "login":limit(s(&auth["login"]),100),"authType":s(&auth["authType"]),
            "version":executable(n,e).map(|p|version(&p,e)).unwrap_or_default()});
    }
    let args: &[&str] = match n {
        "Claude" => &["auth", "status", "--json"],
        "Codex" => &["login", "status"],
        _ => &["login", "--status"],
    };
    let status = if !installed(n) {
        "missing"
    } else if let Ok((c, o, d)) = cli(n, e, args) {
        state(n, c, &o, &d)
    } else {
        "unknown"
    };
    let mut result = json!({"state":status,"checked":now(),"checking":false,"version":executable(n,e).map(|p|version(&p,e)).unwrap_or_default()});
    if status != "signedIn" {
        result["limits"] = V::Null;
        result["updated"] = V::Null;
    }
    result
}
fn rpc(e: &Env, method: &str) -> Result<V> {
    let tmp = tempfile::tempdir()?;
    let mut child = process::spawn(
        Command::new(executable("Codex", e)?)
            .env_clear()
            .envs(agent_env(e.clone()))
            .current_dir(tmp.path())
            .args([
                "app-server",
                "--listen",
                "stdio://",
                "-c",
                "analytics.enabled=false",
            ]),
    )?;
    let mut w = child.stdin.take().unwrap();
    let r = child.stdout.take().unwrap();
    let method = method.to_owned();
    let (tx, rx) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let answer = (|| -> Result<V> {
            use std::io::BufRead;
            writeln!(
                w,
                "{}",
                json!({"id":1,"method":"initialize","params":{"clientInfo":{"name":"arimaops","title":"ArimaOps","version":env!("CARGO_PKG_VERSION")}}})
            )?;
            let mut expected = 1;
            for row in std::io::BufReader::new(r.take(1048576)).lines() {
                let msg: V = serde_json::from_str(&row?)?;
                if msg["id"] != expected || msg.get("method").is_some() {
                    continue;
                }
                ensure!(msg.get("error").is_none(), "Request failed.");
                if expected == 2 {
                    return Ok(msg["result"].clone());
                }
                writeln!(
                    w,
                    "{}\n{}",
                    json!({"method":"initialized"}),
                    json!({"id":2,"method":method,"params":{}})
                )?;
                expected = 2;
            }
            bail!("No answer.")
        })();
        let _ = tx.send(answer);
    });
    let response = rx.recv_timeout(Duration::from_secs(12));
    process::kill(&mut child);
    response?
}
fn reset(v: &V) -> Option<i64> {
    let seconds = if let Some(date) = v.as_str() {
        chrono::DateTime::parse_from_rfc3339(date)
            .ok()?
            .timestamp_millis() as f64
            / 1000.
    } else {
        v.as_f64()?
    };
    (seconds > 0. && seconds < 32503680000.).then_some((seconds * 1000.) as i64)
}
pub(crate) fn windows(n: &str, data: &V) -> Vec<V> {
    let mut out = vec![];
    let mut add = |label: String, row: &V, fraction: bool| {
        if row["disabled"] == true {
            return;
        }
        let used = if fraction {
            row.get("remainingFraction")
                .or_else(|| row.get("remaining_fraction"))
                .and_then(V::as_f64)
                .filter(|x| (0.0..=1.).contains(x))
                .map(|x| ((1. - x) * 1000.).round() / 10.)
        } else {
            row["usedPercent"].as_f64()
        };
        if let Some(u) = used.filter(|x| (0.0..=100.).contains(x)) {
            out.push(json!({"label":label,"used":u,"reset":row.get("resetsAt").or_else(||row.get("resetTime")).or_else(||row.get("reset_time")).and_then(reset)}))
        }
    };
    if n == "Codex" {
        for (key, default) in [("primary", "Primary"), ("secondary", "Secondary")] {
            let row = &data["rateLimits"][key];
            add(
                match row["windowDurationMins"].as_u64() {
                    Some(300) => "5 hours".into(),
                    Some(10080) => "7 days".into(),
                    Some(x) if x > 0 => format!("{x} min"),
                    _ => default.into(),
                },
                row,
                false,
            )
        }
    } else {
        let data = if let Some(c) = data.get("command") {
            if c["name"] != "usage" {
                return vec![];
            }
            &c["data"]
        } else {
            data
        };
        for (i, g) in list(
            data.get("modelGroups")
                .or_else(|| data.get("groups"))
                .unwrap_or(data),
        )
        .iter()
        .take(16)
        .enumerate()
        {
            if g["disabled"] == true {
                continue;
            }
            for row in list(g.get("buckets").unwrap_or(&g["quotaBuckets"]))
                .iter()
                .take(16)
            {
                let label = match s(row
                    .get("bucketId")
                    .or_else(|| row.get("bucket_id"))
                    .unwrap_or(&row["id"]))
                {
                    "gemini-5h" => "Gemini · 5 hours",
                    "gemini-weekly" => "Gemini · 7 days",
                    "3p-5h" => "Third party · 5 hours",
                    "3p-weekly" => "Third party · 7 days",
                    "gemini-argon-wtu-weekly" => "Argon · 7 days",
                    _ => continue,
                };
                add(label.into(), row, true)
            }
            for (k, d) in [
                ("fiveHour", "5 hours"),
                ("weekly", "7 days"),
                ("quotaInfo", "quota"),
            ] {
                add(
                    format!("Group {} · {d}", i + 1),
                    &g[k],
                    g[k]["usedPercent"].is_null(),
                )
            }
        }
    }
    out
}
fn usage(n: &str, e: &Env) -> Result<Vec<V>> {
    let data = if n == "Codex" {
        rpc(e, "account/rateLimits/read")?
    } else {
        let (code, out, _) = cli(n, e, &["usage", "--json"])?;
        ensure!(code == 0, "Usage unavailable.");
        serde_json::from_slice(&out)?
    };
    Ok(windows(n, &data))
}
fn quota(data: &V) -> V {
    let mut limits = vec![];
    let mut unlimited = vec![];
    for (k, l) in [
        ("premium_interactions", "AI credits"),
        ("chat", "Chat"),
        ("completions", "Completions"),
    ] {
        // gh and the CLI use different spellings for the same entitlement.
        let r = data["quota_snapshots"]
            .get(k)
            .unwrap_or(&data["quotaSnapshots"][k]);
        let mut label = l.to_string();
        let used = if r["unlimited"] == true || r["isUnlimitedEntitlement"] == true {
            if r["has_quota"] != false {
                unlimited.push(l);
                continue;
            }
            100.
        } else {
            let Some(percent) = r["percent_remaining"]
                .as_f64()
                .or_else(|| r["remainingPercentage"].as_f64())
            else {
                continue;
            };
            let total = r["entitlement"]
                .as_f64()
                .or_else(|| r["entitlementRequests"].as_f64());
            if total == Some(0.) {
                continue;
            }
            if let (Some(t), Some(left)) = (total, r["remaining"].as_f64()) {
                label += &format!(" · {} of {t} left", left.max(0.))
            }
            ((100. - percent).clamp(0., 100.) * 10.).round() / 10.
        };
        limits.push(json!({"label":label,"used":used,"reset":reset(&r["resetDate"]).or_else(||reset(&data["quota_reset_date_utc"]))}))
    }
    let sku = s(&data["access_type_sku"]);
    let plan = s(&data["copilot_plan"]);
    let plan = if sku == "free_limited_copilot" {
        "Free".into()
    } else if sku.contains("educational") {
        "Education".into()
    } else if plan == "individual" {
        "Pro".into()
    } else {
        plan.trim_start_matches("individual_")
            .split('_')
            .map(|x| {
                let mut c = x.chars();
                c.next()
                    .map(|l| format!("{}{}", l.to_uppercase(), c.as_str()))
                    .unwrap_or_default()
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    json!({"login":s(&data["login"]),"plan":limit(&plan,40),"limits":limits,"unlimited":unlimited,"updated":now(),"error":if limits.is_empty()&&unlimited.is_empty(){"GitHub did not return a Copilot quota for this account."}else{""}})
}
pub fn copilot() -> V {
    let mut e: Env = env::vars().collect();
    e.remove("GH_HOST");
    e.remove("GH_REPO");
    e.insert("GH_PROMPT_DISABLED".into(), "1".into());
    let mut result = quota(&V::Null);
    result["error"] = json!(match cli(
        "gh",
        &e,
        &["api", "--hostname", "github.com", "/copilot_internal/user"]
    ) {
        Ok((0, out, _)) => return quota(&serde_json::from_slice(&out).unwrap_or_default()),
        Ok((_, _, err)) => {
            let t = utf8(&err);
            if t.contains("auth login") || t.contains("401") {
                "Sign in with gh auth login, then read again."
            } else if t.contains("404") || t.contains("403") {
                "This GitHub account has no Copilot plan."
            } else {
                "GitHub could not be reached. Try again."
            }
        }
        _ => "GitHub CLI did not answer.",
    });
    result
}
pub fn models(n: &str, e: Option<&Env>) -> V {
    let mut rows = vec![];
    let mut add = |id: &str, label: &str, choices: Vec<&str>, default: &str, preferred: bool| {
        if model(id).is_ok() && !label.is_empty() && label.len() <= 120 {
            let efforts: Vec<_> = choices
                .into_iter()
                .filter(|x| valid(x).is_ok() && x.len() <= 24 && x.to_lowercase() == *x)
                .collect();
            rows.push(json!({"id":id,"label":label,"efforts":efforts,"defaultEffort":if efforts.contains(&default){default}else{""},"isDefault":preferred}));
        }
    };
    add("", "CLI default", vec![], "", false);
    if n == "Copilot" {
        add("auto", "Auto", vec![], "", false);
        if let Some(catalog) = e.and_then(|e| copilot_rpc(e, "models.list").ok()) {
            for row in list(&catalog["models"]) {
                let key = s(&row["id"]);
                if !key.is_empty() && key != "auto" && row["policy"]["state"] != "disabled" {
                    add(
                        key,
                        row["name"].as_str().unwrap_or(key),
                        list(&row["supportedReasoningEfforts"])
                            .iter()
                            .map(s)
                            .collect(),
                        s(&row["defaultReasoningEffort"]),
                        false,
                    )
                }
            }
        }
    } else if n == "Claude" {
        for a in ["Opus", "Sonnet", "Haiku"] {
            add(
                &a.to_lowercase(),
                a,
                vec!["low", "medium", "high", "xhigh", "max"],
                "",
                false,
            )
        }
    } else if let Some(e) = e {
        if n == "Codex" {
            if let Ok(v) = rpc(e, "model/list") {
                for r in list(&v["data"]) {
                    let key = s(&r["id"]);
                    if !key.is_empty() {
                        add(
                            key,
                            r["displayName"].as_str().unwrap_or(key),
                            list(&r["supportedReasoningEfforts"])
                                .iter()
                                .map(|x| s(&x["reasoningEffort"]))
                                .collect(),
                            s(&r["defaultReasoningEffort"]),
                            r["isDefault"] == true,
                        )
                    }
                }
            }
        } else if let Ok((0, buf, _)) = cli(n, e, &["models"]) {
            for l in utf8(&buf).lines() {
                if let Some((id, label)) = l.split_once('\t') {
                    add(id.trim(), label.trim(), vec![], "", false)
                }
            }
        }
    }
    json!(rows)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profiles() -> Result<()> {
        let t = tempfile::tempdir()?;
        let mut a = Accounts::new(t.path())?;
        let id = a.add("Codex", " Work ")?;
        assert!(a.add("Codex", "work").is_err());
        assert!(a.add("Claude", "System").is_err());
        a.choose("p", "Codex", &id)?;
        assert!(a.forget("Codex", &id).is_err());
        a.set_model("p", "Claude", "haiku")?;
        let a = Accounts::new(t.path())?;
        assert_eq!(a.selected("p", "Codex")?, id);
        assert_eq!(a.snapshot()?["models"]["p"]["Claude"], "haiku");
        let e = a.environment("Codex", &id)?;
        assert!(e["CODEX_HOME"].starts_with(&e["HOME"]));
        assert!(!e.contains_key("OPENAI_API_KEY"));
        assert!(a.environment("Claude", &id).is_err());
        assert!(model("--flag").is_err());
        let copilot = a.add("Copilot", "Work")?;
        a.choose("p", "Copilot", &copilot)?;
        a.set_model("p", "Copilot", "sample-2")?;
        let a = Accounts::new(t.path())?;
        assert_eq!(a.selected("p", "Copilot")?, copilot);
        assert_eq!(a.snapshot()?["models"]["p"]["Copilot"], "sample-2");
        let scope = a.environment("Copilot", &copilot)?;
        assert!(scope["COPILOT_HOME"].starts_with(&scope["HOME"]));
        assert!(scope["GH_CONFIG_DIR"].starts_with(&scope["HOME"]));
        for key in [
            "COPILOT_GITHUB_TOKEN",
            "GH_TOKEN",
            "GITHUB_TOKEN",
            "COPILOT_ALLOW_ALL",
        ] {
            assert!(!scope.contains_key(key));
        }
        assert!(a.environment("Copilot", &id).is_err());
        assert_eq!(login("Copilot", "device")?, ["login", "--device-code"]);
        Ok(())
    }
    #[test]
    fn quotas() {
        let c = windows(
            "Codex",
            &json!({"rateLimits":{"primary":{"windowDurationMins":300,"usedPercent":20,"resetsAt":123},"secondary":{"usedPercent":101}}}),
        );
        assert_eq!(c.len(), 1);
        assert_eq!(c[0]["reset"], 123000);
        let g = windows(
            "Antigravity",
            &json!({"command":{"name":"usage","data":{"groups":[{"buckets":[{"id":"3p-5h","remainingFraction":0.4},{"id":"gemini-weekly","disabled":true,"remainingFraction":0.5}],"weekly":{"remainingFraction":0.7,"resetTime":"2027-01-01T00:00:00Z"}}]}}}),
        );
        assert_eq!(g.len(), 2);
        assert_eq!(g[1]["reset"], 1798761600000i64);
        let q = quota(
            &json!({"private":"PRIVATE","access_type_sku":"educational","quota_snapshots":{"chat":{"unlimited":true},"premium_interactions":{"percent_remaining":70,"remaining":7,"entitlement":10}}}),
        );
        assert!(!q.to_string().contains("PRIVATE"));
        assert_eq!(q["limits"][0]["label"], "AI credits · 7 of 10 left");
        assert_eq!(q["unlimited"], json!(["Chat"]));
    }
    #[test]
    fn logins() {
        assert_eq!(state("Claude", 0, b"{}", b""), "unknown");
        assert_eq!(
            state("Antigravity", 1, b"", b"keyring locked"),
            "keyringBlocked"
        );
        assert_eq!(state("Codex", 1, b"", b"not logged in"), "signedOut");
        assert!(login("Codex", "sso").is_err());
    }
}
