use crate::{
    accounts::{self, Accounts},
    checks,
    common::*,
    copies::{Copy, STALE},
    providers,
    workspace::{identity, Projects},
};
use base64::{engine::general_purpose::STANDARD, Engine};
struct Turn {
    packet: V,
    check: String,
    env: Env,
}
struct Job {
    project: String,
    stop: Stop,
    next: Option<Turn>,
}
struct Inner {
    db: Connection,
    jobs: HashMap<String, Job>,
    closed: bool,
}
#[derive(Clone)]
pub struct Runs {
    state: PathBuf,
    send: Emit,
    inner: Arc<Mutex<Inner>>,
    drained: Arc<std::sync::Condvar>,
    secrets: Arc<Vec<String>>,
}
impl Runs {
    pub fn new(state: &Path, p: &Projects, send: Emit) -> Result<Self> {
        let db = database(&state.join("workspace.sqlite3"))?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS runs(id TEXT PRIMARY KEY,project TEXT,body TEXT);
CREATE TABLE IF NOT EXISTS agent_access(project TEXT PRIMARY KEY,identity TEXT);",
        )?;
        let secrets = Arc::new(
            env::vars()
                .filter_map(|(k, v)| {
                    (v.len() >= 8
                        && ["_KEY", "_TOKEN", "_PASSWORD", "_SECRET"]
                            .iter()
                            .any(|end| k.ends_with(end)))
                    .then_some(v)
                })
                .collect(),
        );
        let this = Self {
            state: state.into(),
            send,
            secrets,
            drained: Arc::default(),
            inner: Arc::new(Mutex::new(Inner {
                db,
                jobs: HashMap::new(),
                closed: false,
            })),
        };
        {
            let mut inner = this.inner.lock().unwrap();
            for mut r in Self::all(&inner.db)? {
                if r["state"] == "working" {
                    let result = (|| -> Result<()> {
                        let root = p.root(s(&r["project"]))?;
                        let c = this.folder(&r, root)?;
                        if !s(&r["_base"]).is_empty() {
                            let delta = c.result(s(&r["_base"]))?;
                            merge(&mut r, delta)
                        } else if c.path.parent().unwrap().exists() {
                            c.remove()?
                        }
                        Ok(())
                    })();
                    if result.is_err() {
                        r["error"]=json!("The private copy could not be checked. Open the original project again.")
                    }
                    finish(&mut r, "interrupted");
                    Self::save(&mut inner.db, &mut r, None)?;
                }
            }
        }
        Ok(this)
    }
    fn all(db: &Connection) -> Result<Vec<V>> {
        let mut q = db.prepare("SELECT body FROM runs")?;
        let mut out = vec![];
        for row in q.query_map([], |r| r.get::<_, String>(0))? {
            let v: V = serde_json::from_str(&row?)?;
            valid(s(&v["id"]))?;
            ensure!(
                v["turns"].is_array() && v["steps"].is_array(),
                "Invalid task record."
            );
            out.push(v)
        }
        Ok(out)
    }
    fn folder(&self, r: &V, root: PathBuf) -> Result<Copy> {
        ensure!(
            identity(&root)? == r["_identity"],
            "Open the original project to continue this task."
        );
        Copy::new(&self.state, root, s(&r["id"]))
    }
    pub fn allowed(&self, k: &str, root: &Path) -> Result<bool> {
        let row = self
            .inner
            .lock()
            .unwrap()
            .db
            .query_row(
                "SELECT identity FROM agent_access WHERE project=?",
                [k],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        Ok(row == Some(identity(root)?))
    }
    pub fn working(&self, k: Option<&str>) -> bool {
        self.inner
            .lock()
            .unwrap()
            .jobs
            .values()
            .any(|j| k.is_none_or(|k| j.project == k))
    }
    fn redact(&self, r: &V, t: &str) -> String {
        let path = self
            .state
            .join("work")
            .join(s(&r["id"]))
            .join(s(&r["_name"]));
        let mut text = providers::plain(t);
        if r["provider"] == "Copilot" {
            text = text.replace("/tmp/project/", "");
        }
        for p in path.ancestors().take(3) {
            let prefix = p.to_string_lossy();
            text = text
                .replace(&format!("{prefix}/"), "")
                .replace(prefix.as_ref(), ".")
        }
        for v in [s(&r["_base"]), s(&r["_previous"]), s(&r["_session"])]
            .into_iter()
            .chain(self.secrets.iter().map(String::as_str))
        {
            if !v.is_empty() {
                text = text.replace(v, "[private]")
            }
        }
        text
    }
    fn public(&self, r: &V) -> V {
        let mut v = r.clone();
        v.as_object_mut()
            .unwrap()
            .retain(|k, _| !k.starts_with('_'));
        let filter = |item: &mut V| {
            for k in [
                "goal", "text", "reply", "output", "command", "error", "path",
            ] {
                if let Some(t) = item[k].as_str() {
                    item[k] = json!(self.redact(r, t))
                }
            }
        };
        filter(&mut v);
        filter(&mut v["check"]);
        for key in ["turns", "steps", "files", "leftOut", "skipped"] {
            if let Some(items) = v.get_mut(key).and_then(V::as_array_mut) {
                for item in items {
                    if matches!(key, "leftOut" | "skipped") {
                        *item = json!(self.redact(r, s(item)))
                    } else {
                        filter(item)
                    }
                }
            }
        }
        v
    }
    pub fn snapshot(&self, p: &Projects) -> Result<Vec<V>> {
        let all = Self::all(&self.inner.lock().unwrap().db)?;
        Ok(all
            .iter()
            .filter(|r| p.has(s(&r["project"])))
            .map(|r| self.public(r))
            .collect())
    }
    fn save(db: &mut Connection, r: &mut V, request: Option<&str>) -> Result<()> {
        r["updated"] = json!(now());
        r["rev"] = json!(r["rev"].as_u64().unwrap_or(0) + 1);
        let tx = db.transaction()?;
        if let Some(req) = request {
            tx.execute(
                "INSERT INTO launches VALUES(?,?,?)",
                [valid(req)?, s(&r["project"]), s(&r["id"])],
            )
            .context("This request was already started.")?;
        }
        tx.execute(
            "INSERT OR REPLACE INTO runs VALUES(?,?,?)",
            params![s(&r["id"]), s(&r["project"]), r.to_string()],
        )?;
        tx.commit()?;
        Ok(())
    }
    fn publish(&self, db: &mut Connection, r: &mut V, request: Option<&str>) -> Result<()> {
        Self::save(db, r, request)?;
        let mut msg = json!({"type":"run","run":self.public(r)});
        if let Some(req) = request {
            msg["request"] = json!(req)
        }
        (self.send)(msg);
        Ok(())
    }
    pub fn handle(&self, p: &Projects, a: &Accounts, q: &V, check: &str) -> Result<()> {
        let k = s(&q["id"]);
        let root = p.root(k)?;
        let action = s(&q["type"]);
        let start = action == "run-start";
        if action == "allow-agents" {
            self.inner.lock().unwrap().db.execute(
                "INSERT OR REPLACE INTO agent_access VALUES(?,?)",
                [k, &identity(&root)?],
            )?;
            (self.send)(json!({"type":"agents-allowed","id":k}));
            return Ok(());
        }
        if start {
            ensure!(
                self.allowed(k, &root)?,
                "Allow agents to work in this project first."
            )
        }
        let mut i = self.inner.lock().unwrap();
        ensure!(!i.closed, "Workspace closing.");
        let mut r = if start {
            let name = s(&q["provider"]);
            let account = a.selected(k, name)?;
            json!({
                "id":token(), "project":k, "goal":q["text"], "provider":name,
                "account":account, "created":now(), "turns":[], "steps":[], "files":[],
                "tree":"", "check":null, "_name":root.file_name().context("Missing project name.")?.to_string_lossy(),
                "_identity":identity(&root)?, "_base":"", "_session":"", "model":"", "effort":""
            })
        } else {
            let raw: String =
                i.db.query_row(
                    "SELECT body FROM runs WHERE id=? AND project=?",
                    [valid(s(&q["run"]))?, k],
                    |r| r.get(0),
                )
                .context("Choose a task in this project.")?;
            serde_json::from_str(&raw)?
        };
        let id = s(&r["id"]).to_string();
        if action == "run-stop" {
            let job = i
                .jobs
                .get_mut(&id)
                .context("This task is no longer working.")?;
            ensure!(
                q["turn"] == list(&r["turns"]).len(),
                "This task is no longer working."
            );
            job.next = None;
            job.stop.store(true, Ordering::Release);
            return Ok(());
        }
        let folder = self.folder(&r, root)?;
        if matches!(action, "run-start" | "run-reply" | "run-check") {
            ensure!(
                i.jobs.contains_key(&id) || i.jobs.len() < 4,
                "Four tasks are already working."
            );
            ensure!(
                check.chars().count() <= 16000 && !check.contains('\0'),
                "Use a project check of up to 16,000 characters."
            );
            let e = if action == "run-check" {
                ensure!(
                    !check.is_empty()
                        && !s(&r["_base"]).is_empty()
                        && r["state"] != "applied"
                        && r["state"] != "working",
                    "Set a project check and choose an unapplied result."
                );
                Env::new()
            } else {
                let t = s(&q["text"]);
                ensure!(
                    !t.trim().is_empty() && t.chars().count() <= 16000 && !t.contains('\0'),
                    "Use 1–16,000 characters of text."
                );
                accounts::model(s(&q["model"]))?;
                let effort = s(&q["effort"]);
                ensure!(
                    effort.len() <= 24
                        && effort.bytes().all(|x| x.is_ascii_lowercase()
                            || x.is_ascii_digit()
                            || b"_-".contains(&x)),
                    "Choose a supported effort."
                );
                accounts::agent_env(a.require(s(&r["provider"]), s(&r["account"]))?)
            };
            let turn = Turn {
                packet: q.clone(),
                check: check.into(),
                env: e,
            };
            if let Some(job) = i.jobs.get_mut(&id) {
                ensure!(
                    job.next.is_none(),
                    "Wait for the previous instruction to start."
                );
                job.next = Some(turn);
                job.stop.store(true, Ordering::Release);
                return Ok(());
            }
            return self.launch(&mut i, folder, r, turn);
        }
        ensure!(
            r["state"] != "working",
            "Stop the task or wait for it to finish."
        );
        if matches!(action, "run-apply" | "run-undo" | "run-discard") {
            ensure!(q["rev"] == r["rev"], STALE)
        }
        if action == "run-commit" {
            ensure!(
                r["state"] == "applied"
                    && r["canUndo"] == true
                    && q["rev"] == r["rev"]
                    && q["tree"] == r["tree"],
                STALE
            );
            let message = s(&q["message"]).trim();
            ensure!(
                !message.is_empty()
                    && message.chars().count() <= 160
                    && !message.chars().any(char::is_control),
                "Enter a single-line commit message of up to 160 characters."
            );
            let commit = folder.commit(&r, message)?;
            r["commit"] = json!(commit);
            r["canUndo"] = json!(false);
            return self
                .publish(&mut i.db, &mut r, None)
                .context("Git committed the files. Reload to check the task receipt.");
        }
        if action == "run-discard" {
            folder.remove()?;
            i.db.execute("DELETE FROM runs WHERE id=?", [&id])?;
            (self.send)(json!({"type":"run-gone","run":id}));
            return Ok(());
        }
        let reverse = action == "run-undo";
        let base = s(&r["_base"]).to_owned();
        ensure!(!base.is_empty(), "This task has no copy yet.");
        if reverse {
            ensure!(
                r["state"] == "applied" && r["canUndo"] == true,
                "There is no application to undo."
            )
        } else {
            ensure!(
                matches!(action, "run-apply" | "run-diff"),
                "Unknown task action."
            );
            if r["state"] != "applied" {
                let result = folder.result(&base)?;
                if result["tree"] != r["tree"] || result["leftOut"] != r["leftOut"] {
                    merge(&mut r, result);
                    r["check"] = V::Null;
                    self.publish(&mut i.db, &mut r, None)?;
                    ensure!(action != "run-apply", STALE);
                }
            }
            if action == "run-diff" {
                let patch = if r["state"] == "applied" && r["_patch"].is_string() {
                    STANDARD.decode(s(&r["_patch"]))?
                } else {
                    folder.patch(&base, s(&r["tree"]))?
                };
                let text = self.redact(&r, &utf8(&patch));
                let size = text.floor_char_boundary((400 * 1024).min(text.len()));
                (self.send)(
                    json!({"type":"run-diff","run":id,"tree":r["tree"],"truncated":size<text.len(),"diff":&text[..size]}),
                );
                return Ok(());
            }
            ensure!(
                q["tree"] == r["tree"]
                    && !list(&r["files"]).is_empty()
                    && matches!(
                        s(&r["state"]),
                        "review" | "failed" | "stopped" | "interrupted"
                    ),
                STALE
            );
        }
        let restored = if reverse && r.get("skipped").is_some() {
            Some(folder.result(s(&r["_previous"]))?)
        } else {
            None
        };
        if let Some(skip) = q.get("skip").filter(|_| !reverse) {
            let delta = folder.subset(&r, skip)?;
            merge(&mut r, delta);
            r["skipped"] = skip.clone();
            r["check"] = V::Null;
        }
        let patch = if reverse {
            String::new()
        } else {
            STANDARD.encode(folder.patch(&base, s(&r["tree"]))?)
        };
        folder.apply(&mut r,reverse,|r| {
            if reverse {
                r["_base"]=r["_previous"].take();
                if let Some(result)=restored {
                    merge(r,result);
                    r.as_object_mut().unwrap().remove("skipped");
                }
                r.as_object_mut().unwrap().remove("_patch");
                merge(r,json!({"state":"review","canUndo":false}));
            } else {
                let tree=r["tree"].clone();
                merge(r,json!({
                    "state":"applied","canUndo":true,"_previous":base,"_base":tree,"_patch":patch
                }));
            }
            Self::save(&mut i.db,r,None)
        })?;
        (self.send)(json!({"type":"run","run":self.public(&r)}));
        Ok(())
    }
    fn launch(&self, i: &mut Inner, c: Copy, mut r: V, t: Turn) -> Result<()> {
        let q = t.packet;
        let req = if q["type"] == "run-start" {
            Some(valid(s(&q["request"]))?)
        } else {
            None
        };
        let body = if q["type"] != "run-check" {
            if q.get("model").is_some() {
                r["model"] = json!(s(&q["model"]));
                r["effort"] = json!(s(&q["effort"]));
            }
            let text = s(&q["text"]);
            let mut prompt = text.to_string();
            if s(&r["_session"]).is_empty() {
                if !list(&r["turns"]).is_empty() {
                    prompt += &format!("\n\nOriginal request, for context:\n{}", s(&r["goal"]))
                }
                prompt+="\n\nWork only in this folder. It is a private copy. Do not open files outside it. Do not commit, push, or change Git settings. Installed packages such as node_modules are not copied, but the project check can use them. Follow AGENTS.md or CLAUDE.md if present. Keep the change as small as the task allows. ";
                // Without this, agents guess at packages or build their own venv inside the copy.
                if c.root.join(".venv/bin/python").is_file() {
                    prompt += &format!(
                        "The project's Python packages are installed: run Python as {}/.venv/bin/python (read-only use is allowed). ",
                        c.root.display()
                    )
                }
                if c.root.join("node_modules").is_dir() {
                    prompt += &format!(
                        "The project's Node packages are installed in {}/node_modules (read-only). ",
                        c.root.display()
                    )
                }
                prompt += "Do not create virtual environments or install packages in this copy. ";
                if !t.check.is_empty() {
                    prompt += &format!(
                        "The project check is `{}` and ArimaOps runs it afterwards. ",
                        t.check
                    )
                }
                prompt += "Finish with a short plain summary of what changed and anything not done."
            } else if r["check"]["ok"] == false
                && text.trim().to_lowercase().starts_with("fix the check")
            {
                prompt += &format!(
                    "\n\n{}\n{}",
                    s(&r["check"]["command"]),
                    s(&r["check"]["output"])
                )
            }
            r["turns"]
                .as_array_mut()
                .unwrap()
                .push(json!({"text":text,"at":now(),"finished":null,"outcome":"","reply":""}));
            Some(prompt)
        } else {
            None
        };
        for k in ["_previous", "_patch", "_permissions", "skipped", "commit"] {
            r.as_object_mut().unwrap().remove(k);
        }
        merge(
            &mut r,
            json!({"state":"working","phase":"preparing","canUndo":false,"error":"","check":null,"leftOut":[]}),
        );
        let stop = Stop::default();
        let id = s(&r["id"]).to_owned();
        self.publish(&mut i.db, &mut r, req)?;
        i.jobs.insert(
            id.clone(),
            Job {
                project: s(&r["project"]).into(),
                stop: stop.clone(),
                next: None,
            },
        );
        let this = self.clone();
        thread::spawn(move || {
            this.worker(&mut r, &c, body, &t.check, t.env, &stop);
            let mut inner = this.inner.lock().unwrap();
            let next = inner.jobs.remove(&id).and_then(|x| x.next);
            let status = if stop.load(Ordering::Acquire) {
                r["error"] = json!("");
                "stopped"
            } else if !s(&r["error"]).is_empty() {
                "failed"
            } else if !list(&r["files"]).is_empty() || !list(&r["leftOut"]).is_empty() {
                "review"
            } else {
                "answered"
            };
            finish(&mut r, status);
            let result = this.publish(&mut inner.db, &mut r, None).and_then(|_| {
                if !inner.closed {
                    if let Some(turn) = next {
                        return this.launch(&mut inner, c, r, turn);
                    }
                }
                Ok(())
            });
            if inner.jobs.is_empty() {
                this.drained.notify_all();
            }
            if let Err(e) = result {
                (this.send)(json!({"type":"error","run":id,"message":e.to_string()}));
            }
        });
        Ok(())
    }
    fn worker(&self, r: &mut V, c: &Copy, body: Option<String>, check: &str, e: Env, stop: &Stop) {
        let publish = |r: &mut V| self.publish(&mut self.inner.lock().unwrap().db, r, None);
        let result = (|| -> Result<()> {
            ensure!(identity(&c.root)? == r["_identity"], "Project changed.");
            if stop.load(Ordering::Relaxed) {
                return Ok(());
            }
            if s(&r["_base"]).is_empty() {
                r["_base"] = json!(c.create()?);
                publish(r)?
            }
            if let Some(text) = &body {
                c.links()?;
                r["phase"] = json!("thinking");
                publish(r)?;
                match providers::execute(r, &c.path, &e, text, stop, publish) {
                    Ok(answer) => {
                        let reply = self.redact(r, &answer);
                        r["turns"].as_array_mut().unwrap().last_mut().unwrap()["reply"] =
                            json!(reply)
                    }
                    Err(err) => r["error"] = json!(err.to_string()),
                }
            }
            if !check.is_empty() && !stop.load(Ordering::Relaxed) {
                c.links()?;
                r["phase"] = json!("checking");
                publish(r)?;
                let mut result = checks::check(&c.root, &c.path, check, stop);
                result["output"] = json!(self.redact(r, s(&result["output"])));
                r["check"] = result;
            }
            Ok(())
        })();
        if let Err(e) = result {
            r["error"] = json!(e.to_string())
        }
        if !s(&r["_base"]).is_empty() {
            match c.result(s(&r["_base"])) {
                Ok(delta) => {
                    merge(r, delta);
                    if list(&r["files"]).is_empty()
                        && list(&r["leftOut"]).is_empty()
                        && !stop.load(Ordering::Relaxed)
                    {
                        if body.is_some()
                            && s(&r["error"]).is_empty()
                            && list(&r["turns"])
                                .last()
                                .is_none_or(|turn| s(&turn["reply"]).trim().is_empty())
                        {
                            r["error"]=json!("The agent ended without an answer. One of its actions may have been blocked.");
                            r["check"] = V::Null;
                        }
                        if !s(&r["error"]).is_empty()
                            && list(&r["turns"]).len() == 1
                            && c.remove().is_ok()
                        {
                            merge(r, json!({"_base":"","_session":"","tree":""}))
                        }
                    }
                }
                Err(e) => merge(
                    r,
                    json!({"error":e.to_string(),"tree":"","files":[],"leftOut":[]}),
                ),
            }
        }
    }
    pub fn close(&self) {
        let mut inner = self.inner.lock().unwrap();
        inner.closed = true;
        for j in inner.jobs.values() {
            j.stop.store(true, Ordering::Release)
        }
        // Let process supervisors terminate the whole group and persist the last task state
        // before leaving the main loop. A slow filesystem must not prevent shutdown.
        let _drain = self
            .drained
            .wait_timeout_while(inner, Duration::from_secs(4), |i| !i.jobs.is_empty());
    }
}
fn finish(r: &mut V, state: &str) {
    merge(r, json!({"state":state,"phase":""}));
    if let Some(t) = r["turns"].as_array_mut().and_then(|v| v.last_mut()) {
        if t["finished"].is_null() {
            merge(t, json!({"finished":now(),"outcome":state}))
        }
    }
}

#[test]
fn interruption_and_approval() -> Result<()> {
    use crate::{storage::Store, workspace::*};
    let tmp = tempfile::tempdir()?;
    let state = tmp.path().join("state");
    let store = Store::open(&state)?;
    let mut p = Projects::new(&store.db, &[])?;
    let key = p.create(&store.db, "project", tmp.path().to_str().unwrap())?;
    let a = Accounts::new(&state)?;
    let emit: Emit = Arc::new(|_| {});
    let runs = Runs::new(&state, &p, emit.clone())?;
    let root = p.root(&key)?;
    assert!(!runs.allowed(&key, &root)?);
    runs.handle(&p, &a, &json!({"id":key,"type":"allow-agents"}), "")?;
    assert!(runs.allowed(&key, &root)?);
    let c = Copy::new(&state, root.clone(), "abc")?;
    fs::write(root.join("README.md"), "base\n")?;
    let base = c.create()?;
    fs::write(c.path.join("file"), "a")?;
    fs::write(c.path.join("README.md"), "agent\n")?;
    fs::write(root.join("README.md"), "owner\n")?;
    let mut r = json!({"id":"abc","project":key,"_name":"project","_base":base,"_identity":identity(&root)?,"_session":"private","state":"working","turns":[{"text":"test"}],"steps":[],"check":null,"files":[]});
    Runs::save(&mut runs.inner.lock().unwrap().db, &mut r, Some("request"))?;
    assert!(store.reserve(&key, "main", "request").is_err());
    drop(runs);
    let runs = Runs::new(&state, &p, emit)?;
    let r = runs.snapshot(&p)?.remove(0);
    assert_eq!(r["state"], "interrupted");
    assert!(r.get("_session").is_none());
    assert_eq!(list(&r["files"]).len(), 2);
    let mut q = json!({"id":key,"run":"abc","type":"run-apply","tree":r["tree"],"rev":1});
    assert!(runs.handle(&p, &a, &q, "").is_err());
    q["rev"] = r["rev"].clone();
    assert!(runs.handle(&p, &a, &q, "").is_err());
    assert!(!root.join("file").exists());
    for skip in [
        json!(["unknown"]),
        json!(["README.md", "file"]),
        json!(["README.md", "README.md"]),
        json!("README.md"),
    ] {
        q["skip"] = skip;
        assert!(runs.handle(&p, &a, &q, "").is_err());
    }
    q["skip"] = json!(["README.md"]);
    runs.handle(&p, &a, &q, "")?;
    assert_eq!(fs::read(root.join("file"))?, b"a");
    let receipt = runs.snapshot(&p)?.remove(0);
    assert_eq!(receipt["skipped"], q["skip"]);
    assert_eq!(list(&receipt["files"]).len(), 1);
    assert_eq!(fs::read(root.join("README.md"))?, b"owner\n");
    q["rev"] = receipt["rev"].clone();
    q["type"] = json!("run-undo");
    runs.handle(&p, &a, &q, "")?;
    assert!(!root.join("file").exists());
    assert_eq!(fs::read(root.join("README.md"))?, b"owner\n");
    assert_eq!(list(&runs.snapshot(&p)?[0]["files"]).len(), 2);
    Ok(())
}
