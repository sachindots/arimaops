use crate::review::{self, Tier};
use crate::{
    accounts::{self, Accounts, NAMES},
    checks,
    common::*,
    copies::{Copy, STALE},
    plan, providers,
    workspace::{identity, Projects},
};
use base64::{engine::general_purpose::STANDARD, Engine};
struct Turn {
    packet: V,
    check: String,
    env: Env,
}
type Starter<'a> = dyn FnMut(&Runs, &mut Inner, Copy, V, Turn) -> Result<()> + 'a;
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
    /// Set when a job ends or a result is applied; the desk loop then calls `pump`.
    dirty: Arc<AtomicBool>,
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
            dirty: Arc::new(AtomicBool::new(true)),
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
        v["stuck"] = json!(stuck(r));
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
        // A planner run is a start on the Deep tier that reads the project and changes nothing.
        let planner = action == "run-planner";
        let start = action == "run-start" || planner;
        let tier = if planner {
            Tier::Deep
        } else {
            Tier::parse(&q["tier"])?
        };
        // An untouched model and effort mean Auto: the tier decides. A manual choice records no tier.
        let auto = planner || s(&q["model"]).is_empty() && s(&q["effort"]).is_empty();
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
            ensure!(
                (q["after"].is_null() || list(&q["after"]).len() <= 5 && q["after"].is_array())
                    && list(&q["after"]).iter().all(|x| valid(s(x)).is_ok())
                    && (s(&q["plan"]).is_empty() || valid(s(&q["plan"])).is_ok()),
                "Choose up to five earlier tasks to wait for."
            );
            let name = s(&q["provider"]);
            ensure!(
                !planner || name != "Copilot",
                "Copilot can't plan. Choose Claude, Codex or Antigravity for Plan first."
            );
            let mut r = record(
                &root,
                k,
                a.selected(k, name)?,
                name,
                s(&q["text"]),
                auto.then_some(tier),
                check,
            )?;
            merge(
                &mut r,
                json!({"after":if q["after"].is_null() { json!([]) } else { q["after"].clone() },"plan":s(&q["plan"]),"planner":planner}),
            );
            r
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
        ensure!(
            r["state"] != "queued" || action == "run-discard",
            "This task is waiting to start. Cancel it or wait."
        );
        if matches!(
            action,
            "run-start" | "run-planner" | "run-reply" | "run-check"
        ) {
            // A new task past the limit waits in the queue; replies and checks need a slot now.
            let full = !i.jobs.contains_key(&id) && i.jobs.len() >= 4;
            ensure!(!full || start, "Four tasks are already working.");
            let mut hold = None;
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
                hold = review::held(a, s(&r["provider"]), s(&r["account"]));
                if let (false, Some(why)) = (start, &hold) {
                    bail!(why.clone());
                }
                accounts::agent_env(a.require(s(&r["provider"]), s(&r["account"]))?)
            };
            let mut packet = q.clone();
            packet["type"] = json!(if start { "run-start" } else { action });
            if start && auto {
                let (m, e) = review::pick(tier, s(&r["provider"]), "", &review::routes()?);
                packet["model"] = json!(m);
                packet["effort"] = json!(e);
            }
            if start && (full || hold.is_some() || unmet(&i.db, &r["after"]) > 0) {
                merge(
                    &mut r,
                    json!({"state":"queued","held":hold.unwrap_or_default(),"_queue":{"packet":packet,"check":check}}),
                );
                return self.publish(&mut i.db, &mut r, Some(valid(s(&q["request"]))?));
            }
            let turn = Turn {
                packet,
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
            if r["state"] != "queued" {
                folder.remove()?;
            }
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
                    scope(&mut r, check);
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
        self.dirty.store(true, Ordering::Release);
        Ok(())
    }
    fn launch(&self, i: &mut Inner, c: Copy, mut r: V, t: Turn) -> Result<()> {
        let q = t.packet;
        let req = if q["type"] == "run-start" && r["state"] != "queued" {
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
            if r["planner"] == true {
                // Every planner turn restates the instructions, so a reply in a fresh session still plans.
                prompt = plan::prompt(text, &t.check)
            } else if s(&r["_session"]).is_empty() {
                if !list(&r["turns"]).is_empty() {
                    prompt += &format!("\n\nOriginal request, for context:\n{}", s(&r["goal"]))
                }
                prompt+="\n\nWork only in this folder. It is a private copy. Do not open files outside it. Do not commit, push, or change Git settings. Installed packages such as node_modules are not copied, but the project check can use them. Follow AGENTS.md or CLAUDE.md if present. ";
                // A plan card lists its own files; a plain task only gets the general rule.
                prompt += if s(&r["plan"]).is_empty() {
                    "Keep the change as small as the task allows. "
                } else {
                    "Change only the files listed above; say so if the task needs others. "
                };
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
                prompt +=
                    "Finish with a short plain summary of what changed and anything not done. ";
                prompt += r#"If a choice only the person can make blocks you, end with one ```a2ui block holding an A2UI ChoicePicker with 2 to 6 choices, such as {"id":"root","component":"ChoicePicker","label":"Which layout?","options":[{"label":"One page","value":"one"},{"label":"Two pages","value":"two"}],"value":[]}"#
            } else if r["check"]["ok"] == false
                && text.trim().to_lowercase().starts_with("fix the check")
            {
                let out = s(&r["check"]["output"]);
                prompt += &format!(
                    "\n\n{}\n{}",
                    s(&r["check"]["command"]),
                    if s(&r["plan"]).is_empty() {
                        out.into()
                    } else {
                        failing(out)
                    }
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
            let again = (t.check.clone(), t.env.clone());
            this.worker(&mut r, &c, body, &t.check, t.env, &stop);
            if r["planner"] == true && s(&r["error"]).is_empty() && !stop.load(Ordering::Acquire) {
                let reply = list(&r["turns"])
                    .last()
                    .map(|x| s(&x["reply"]).to_string())
                    .unwrap_or_default();
                match plan::parse(&reply, &NAMES) {
                    Ok(p) => r["planned"] = json!(p),
                    Err(e) => {
                        r["planned"] = V::Null;
                        r["error"] = json!(format!("Planner reply could not be read. {e}"))
                    }
                }
            }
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
            let next = next.or_else(|| {
                if !matches!(status, "review" | "answered") {
                    return None;
                }
                let (check, env) = again;
                escalate(&mut r).map(|packet| Turn { packet, check, env })
            });
            let result = this.publish(&mut inner.db, &mut r, None).and_then(|_| {
                if !inner.closed {
                    if let Some(turn) = next {
                        return this.launch(&mut inner, c, r, turn);
                    }
                }
                Ok(())
            });
            this.dirty.store(true, Ordering::Release);
            if inner.jobs.is_empty() {
                this.drained.notify_all();
            }
            if let Err(e) = result {
                (this.send)(json!({"type":"error","run":id,"message":e.to_string()}));
            }
        });
        Ok(())
    }
    /// Approve a plan: check the edited plan again, then queue one run per card. Returns the project
    /// check the runs use: the plan's own when the user chose it and the project had none.
    pub fn run_plan(&self, p: &Projects, a: &Accounts, q: &V, check: &str) -> Result<String> {
        let k = s(&q["id"]);
        let root = p.root(k)?;
        ensure!(
            self.allowed(k, &root)?,
            "Allow agents to work in this project first."
        );
        let usable: Vec<&str> = NAMES
            .into_iter()
            .filter(|n| {
                a.selected(k, n)
                    .is_ok_and(|id| a.require(n, &id).is_ok() && review::held(a, n, &id).is_none())
            })
            .collect();
        let plan = plan::parse(&q["plan"].to_string(), &usable)?;
        ensure!(
            plan.questions.is_empty(),
            "Answer the planner's questions first."
        );
        ensure!(plan.looks.len() <= 1, "Choose one look first.");
        let check = if q["useCheck"] == true && check.is_empty() {
            plan.check.trim()
        } else {
            check
        };
        ensure!(
            check.chars().count() <= 16000 && !check.contains('\0'),
            "Use a project check of up to 16,000 characters."
        );
        let routes = review::routes()?;
        let mut i = self.inner.lock().unwrap();
        ensure!(!i.closed, "Workspace closing.");
        let raw: String =
            i.db.query_row(
                "SELECT body FROM runs WHERE id=? AND project=?",
                [valid(s(&q["run"]))?, k],
                |r| r.get(0),
            )
            .context("Choose a plan in this project.")?;
        let mut planner: V = serde_json::from_str(&raw)?;
        ensure!(
            planner["planner"] == true
                && planner["state"] != "working"
                && list(&planner["workers"]).is_empty(),
            "This plan has already started."
        );
        let (mut ids, mut runs) = (HashMap::new(), vec![]);
        for (n, c) in plan.cards.iter().enumerate() {
            let text = plan::brief(&plan, c);
            ensure!(
                text.chars().count() <= 16000,
                "Task {} is too long. Shorten it to 16,000 characters.",
                c.id
            );
            let (model, effort) = review::pick(c.tier, &c.agent, "", &routes);
            let mut r = record(
                &root,
                k,
                a.selected(k, &c.agent)?,
                &c.agent,
                &text,
                Some(c.tier),
                check,
            )?;
            let after: Vec<&String> = c.after.iter().map(|x| &ids[x]).collect();
            let created = r["created"].as_i64().unwrap_or(0) + n as i64;
            merge(
                &mut r,
                json!({"title":c.title,"owns":c.owns,"after":after,"plan":planner["id"],"state":"queued","held":"",
                    // Cards start in their listed order when slots are short.
                    "created":created,
                    "_queue":{"packet":{"type":"run-start","id":k,"text":text,"model":model,"effort":effort},"check":check}}),
            );
            ids.insert(c.id, s(&r["id"]).to_string());
            runs.push(r);
        }
        merge(
            &mut planner,
            json!({"planned":plan,"workers":runs.iter().map(|r| r["id"].clone()).collect::<Vec<_>>()}),
        );
        for mut r in runs {
            self.publish(&mut i.db, &mut r, None)?;
        }
        self.publish(&mut i.db, &mut planner, None)?;
        self.dirty.store(true, Ordering::Release);
        Ok(check.to_string())
    }
    pub fn take_dirty(&self) -> bool {
        self.dirty.swap(false, Ordering::AcqRel)
    }
    /// Start the oldest queued runs that have a free slot, finished dependencies and an agent that is not held.
    /// Safe to call any number of times: a started run is no longer queued.
    pub fn pump(&self, p: &Projects, a: &Accounts) {
        self.pump_with(p, a, &mut |this, i, c, r, t| this.launch(i, c, r, t))
    }
    fn pump_with(&self, p: &Projects, a: &Accounts, go: &mut Starter) {
        let mut i = self.inner.lock().unwrap();
        if i.closed {
            return;
        }
        let mut rows = Self::queued(&i.db).unwrap_or_default();
        rows.sort_by_key(|r| (r["created"].as_i64().unwrap_or(0), s(&r["id"]).to_string()));
        for mut r in rows {
            if i.jobs.len() >= 4 {
                break;
            }
            if unmet(&i.db, &r["after"]) > 0 {
                continue;
            }
            let ready = (|| -> Result<(Copy, Turn)> {
                if let Some(why) = review::held(a, s(&r["provider"]), s(&r["account"])) {
                    bail!(why)
                }
                let env = accounts::agent_env(a.require(s(&r["provider"]), s(&r["account"]))?);
                let c = self.folder(&r, p.root(s(&r["project"]))?)?;
                let q = &r["_queue"];
                let check = s(&q["check"]).into();
                Ok((
                    c,
                    Turn {
                        packet: q["packet"].clone(),
                        check,
                        env,
                    },
                ))
            })();
            match ready {
                Ok((c, t)) => {
                    r.as_object_mut().unwrap().remove("_queue");
                    r["held"] = json!("");
                    if let Err(e) = go(self, &mut i, c, r.clone(), t) {
                        (self.send)(
                            json!({"type":"error","run":s(&r["id"]),"message":e.to_string()}),
                        );
                    }
                }
                Err(e) if r["held"] != e.to_string() => {
                    r["held"] = json!(e.to_string());
                    let _ = self.publish(&mut i.db, &mut r, None);
                }
                Err(_) => {}
            }
        }
    }
    fn queued(db: &Connection) -> Result<Vec<V>> {
        let mut q = db.prepare("SELECT body FROM runs WHERE body LIKE '%\"state\":\"queued\"%'")?;
        let rows = q.query_map([], |r| r.get::<_, String>(0))?;
        let mut out = vec![];
        for row in rows {
            let v: V = serde_json::from_str(&row?)?;
            if v["state"] == "queued" {
                out.push(v)
            }
        }
        Ok(out)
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
            if !check.is_empty() && r["planner"] != true && !stop.load(Ordering::Relaxed) {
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
                    scope(r, check);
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
/// A file in a task's copy of the project, for a preview: (copy root, file). Hidden files and
/// links that leave the copy are refused, so a preview shows only the task's own files.
// shortcut: names with spaces or other characters are refused; percent-decode paths if pages need them.
pub fn page(state: &Path, run: &str, file: &str) -> Result<(PathBuf, PathBuf)> {
    let gone = || anyhow!("This task's files are gone.");
    let mut dirs = fs::read_dir(state.join("work").join(valid(run)?))
        .map_err(|_| gone())?
        .flatten()
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.') && e.path().is_dir());
    let root = match (dirs.next(), dirs.next()) {
        (Some(d), None) => d.path().canonicalize()?,
        _ => return Err(gone()),
    };
    ensure!(
        file.len() <= 400
            && file.split('/').all(|x| {
                x.chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
                    && x.chars()
                        .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
            }),
        "Preview works for files with plain names, such as index.html."
    );
    let path = root
        .join(file)
        .canonicalize()
        .map_err(|_| anyhow!("{file} is not in this task."))?;
    ensure!(
        path.starts_with(&root) && path.is_file(),
        "{file} is not in this task."
    );
    Ok((root, path))
}
fn record(
    root: &Path,
    k: &str,
    account: String,
    name: &str,
    text: &str,
    tier: Option<Tier>,
    check: &str,
) -> Result<V> {
    Ok(json!({
        "id":token(), "project":k, "goal":text, "provider":name,
        "account":account, "created":now(), "turns":[], "steps":[], "files":[],
        "tree":"", "check":null, "after":[], "plan":"", "attempt":0, "tier":tier.map(Tier::name),
        "features":features(text, !check.is_empty()),
        "_name":root.file_name().context("Missing project name.")?.to_string_lossy(),
        "_identity":identity(root)?, "_base":"", "_session":"", "model":"", "effort":""
    }))
}
/// Plan runs list the files they changed outside their card, so the task page can warn before Apply.
fn scope(r: &mut V, check: &str) {
    if !s(&r["plan"]).is_empty() {
        r["outOfScope"] = json!(plan::outside(r, check))
    }
}
/// How many of these runs are not applied yet. A run that no longer exists never will be.
fn unmet(db: &Connection, after: &V) -> usize {
    list(after)
        .iter()
        .filter(|id| {
            db.query_row("SELECT body FROM runs WHERE id=?", [s(id)], |r| {
                r.get::<_, String>(0)
            })
            .ok()
            .and_then(|b| serde_json::from_str::<V>(&b).ok())
            .is_none_or(|v| v["state"] != "applied")
        })
        .count()
}
/// The failing lines of a check, at most about 2,000 characters; the tail when nothing looks like a failure.
fn failing(out: &str) -> String {
    const WORDS: [&str; 8] = [
        "fail",
        "error",
        "panic",
        "assert",
        "not ok",
        "traceback",
        "exception",
        "expected",
    ];
    let hits: Vec<&str> = out
        .lines()
        .filter(|l| {
            let l = l.to_lowercase();
            WORDS.iter().any(|w| l.contains(w)) || l.contains('✗') || l.contains('✖')
        })
        .collect();
    let text = if hits.is_empty() {
        out.trim().into()
    } else {
        hits.join("\n")
    };
    let skip = text.chars().count().saturating_sub(2000);
    if skip == 0 {
        text
    } else {
        format!("…{}", text.chars().skip(skip).collect::<String>())
    }
}
/// After a plan run's turn ends with a failing check: one "Fix the check" turn, then one turn on the next
/// tier in a fresh session, then nothing, so the run stops at review. Returns the packet for that turn.
/// Normal runs, manual models (no saved tier) and Deep never go further.
fn escalate(r: &mut V) -> Option<V> {
    if s(&r["plan"]).is_empty() || r["check"]["ok"] != false || !s(&r["error"]).is_empty() {
        return None;
    }
    match r["attempt"].as_u64().unwrap_or(0) {
        0 => {
            r["attempt"] = json!(1);
            Some(json!({"type":"run-reply","text":"Fix the check"}))
        }
        1 => {
            let next = match r["tier"].as_str()? {
                "quick" => Tier::Standard,
                "standard" => Tier::Deep,
                _ => return None,
            };
            let (model, effort) =
                review::pick(next, s(&r["provider"]), "", &review::routes().ok()?);
            let text = format!(
                "Fix the check\n\n{}\n{}",
                s(&r["check"]["command"]),
                failing(s(&r["check"]["output"]))
            );
            merge(r, json!({"attempt":2,"tier":next.name(),"_session":""}));
            Some(json!({"type":"run-reply","text":text,"model":model,"effort":effort}))
        }
        _ => None,
    }
}
/// The same edit or command four times in a row in the current turn.
fn stuck(r: &V) -> bool {
    let steps = list(&r["steps"]);
    let Some(last) = steps.last() else {
        return false;
    };
    r["state"] == "working"
        && last["turn"].as_u64() == (list(&r["turns"]).len() as u64).checked_sub(1)
        && matches!(s(&last["kind"]), "command" | "edit")
        && steps.len() >= 4
        && steps[steps.len() - 4..].iter().all(|x| {
            x["turn"] == last["turn"] && x["kind"] == last["kind"] && x["text"] == last["text"]
        })
}
/// Free signals saved per run so a routing rule can be tuned from real outcomes later.
/// shortcut: files_named counts file-like words, so "e.g" counts; tune when the data shows it matters.
fn features(text: &str, has_check: bool) -> V {
    let files: HashSet<&str> = text
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '_'))
        .filter(|w| {
            Path::new(w).extension().is_some_and(|e| {
                (1..=5).contains(&e.len())
                    && e.as_encoded_bytes()[0].is_ascii_alphabetic()
                    && e.as_encoded_bytes().iter().all(u8::is_ascii_alphanumeric)
            }) && Path::new(w).file_stem().is_some_and(|x| !x.is_empty())
        })
        .collect();
    let verb: String = text
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_lowercase()
        .chars()
        .take(20)
        .collect();
    json!({"chars":text.chars().count(),"files_named":files.len(),"has_check":has_check,"verb":verb})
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
fn a_preview_reads_only_the_task_copy() -> Result<()> {
    let state = tempfile::tempdir()?;
    let outside = state.path().join("secret.txt");
    fs::write(&outside, "key")?;
    let copy = state.path().join("work/run1/site");
    fs::create_dir_all(copy.join("styles"))?;
    fs::create_dir_all(state.path().join("work/run1/.copilot-sessions"))?;
    fs::write(copy.join("index.html"), "<h1>Hi</h1>")?;
    fs::write(copy.join("styles/main.css"), "h1{}")?;
    fs::write(copy.join(".env"), "TOKEN=1")?;
    std::os::unix::fs::symlink(&outside, copy.join("leak.txt"))?;
    let (root, file) = page(state.path(), "run1", "styles/main.css")?;
    assert_eq!(
        (root, file),
        (
            copy.canonicalize()?,
            copy.canonicalize()?.join("styles/main.css")
        )
    );
    for bad in [
        ".env",
        "../secret.txt",
        "leak.txt",
        "/etc/passwd",
        "styles",
        "",
        "a b.html",
        "missing.html",
    ] {
        assert!(page(state.path(), "run1", bad).is_err(), "{bad}");
    }
    assert!(page(state.path(), "../run1", "index.html").is_err());
    assert!(page(state.path(), "run2", "index.html").is_err());
    Ok(())
}
#[test]
fn features_are_free_signals() {
    assert_eq!(
        features(
            "Fix the bug in src/app.rs and ./README.md, then src/app.rs",
            true
        ),
        json!({"chars":58,"files_named":2,"has_check":true,"verb":"fix"})
    );
    assert_eq!(
        features("Résumé-Builder-with-a-very-long-first-word now", false)["verb"],
        "résumé-builder-with-"
    );
    assert_eq!(features("update v1.2.3 docs", false)["files_named"], 0);
    assert_eq!(features("", false)["verb"], "");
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

#[cfg(test)]
mod queue {
    use super::*;
    use crate::{storage::Store, workspace::*};
    struct Rig {
        _tmp: tempfile::TempDir,
        state: PathBuf,
        p: Projects,
        a: Accounts,
        key: String,
        runs: Runs,
        events: Arc<Mutex<Vec<V>>>,
    }
    fn rig() -> Result<Rig> {
        let tmp = tempfile::tempdir()?;
        let state = tmp.path().join("state");
        let store = Store::open(&state)?;
        let mut p = Projects::new(&store.db, &[])?;
        let key = p.create(&store.db, "project", tmp.path().to_str().unwrap())?;
        let mut a = Accounts::new(&state)?;
        a.blocked = false;
        a.status = json!({"Claude":{"system":{"state":"signedIn"}}});
        let events = Arc::new(Mutex::new(vec![]));
        let log = events.clone();
        let runs = Runs::new(&state, &p, Arc::new(move |e| log.lock().unwrap().push(e)))?;
        runs.handle(&p, &a, &json!({"id":key,"type":"allow-agents"}), "")?;
        Ok(Rig {
            _tmp: tmp,
            state,
            p,
            a,
            key,
            runs,
            events,
        })
    }
    fn job(key: &str) -> Job {
        Job {
            project: key.into(),
            stop: Stop::default(),
            next: None,
        }
    }
    impl Rig {
        fn fill(&self, n: usize) {
            let mut i = self.runs.inner.lock().unwrap();
            for k in 0..n {
                i.jobs.insert(format!("busy{k}"), job(&self.key));
            }
        }
        fn put(&self, id: &str, state: &str, created: i64, after: V) {
            let root = self.p.root(&self.key).unwrap();
            let mut r = json!({"id":id,"project":self.key,"goal":"x","provider":"Claude","account":"system",
                "created":created,"turns":[],"steps":[],"files":[],"state":state,"after":after,"plan":"","attempt":0,
                "held":"","_name":"project","_identity":identity(&root).unwrap(),"_base":"","_session":"",
                "_queue":{"packet":{"type":"run-start","text":"x"},"check":""}});
            Runs::save(&mut self.runs.inner.lock().unwrap().db, &mut r, None).unwrap();
        }
        fn state(&self, id: &str) -> V {
            let all = Runs::all(&self.runs.inner.lock().unwrap().db).unwrap();
            all.into_iter().find(|r| r["id"] == id).unwrap()
        }
        /// A pump that marks runs working instead of launching an agent.
        fn pump(&self) -> Vec<String> {
            let mut started = vec![];
            self.runs
                .pump_with(&self.p, &self.a, &mut |_, i, _, mut r, _| {
                    started.push(s(&r["id"]).to_string());
                    r["state"] = json!("working");
                    Runs::save(&mut i.db, &mut r, None)?;
                    i.jobs.insert(s(&r["id"]).into(), job(&self.key));
                    Ok(())
                });
            started
        }
    }
    #[test]
    fn a_fifth_start_queues_and_keeps_its_request() -> Result<()> {
        let t = rig()?;
        t.fill(4);
        let q = json!({"id":t.key,"type":"run-start","text":"fifth","provider":"Claude","request":"req1","tier":"quick","after":["a"],"plan":"pl"});
        t.runs.handle(&t.p, &t.a, &q, "make test")?;
        let r = t.runs.snapshot(&t.p)?.remove(0);
        assert_eq!(
            (r["state"].clone(), r["plan"].clone()),
            (json!("queued"), json!("pl"))
        );
        assert_eq!(
            (r["after"].clone(), r["attempt"].clone(), r["tier"].clone()),
            (json!(["a"]), json!(0), json!("quick"))
        );
        assert!(r.get("_queue").is_none());
        assert_eq!(t.events.lock().unwrap().last().unwrap()["request"], "req1");
        // The same request id can not queue twice, and replies still need a free slot.
        assert!(t.runs.handle(&t.p, &t.a, &q, "").is_err());
        let reply = json!({"id":t.key,"type":"run-reply","run":r["id"],"text":"more"});
        assert!(t.runs.handle(&t.p, &t.a, &reply, "").is_err());
        // Cancelling deletes it without touching any copy.
        let gone = json!({"id":t.key,"type":"run-discard","run":r["id"],"rev":r["rev"]});
        t.runs.handle(&t.p, &t.a, &gone, "")?;
        assert!(t.runs.snapshot(&t.p)?.is_empty());
        Ok(())
    }
    #[test]
    fn the_queue_starts_oldest_first_when_a_slot_frees_and_never_twice() -> Result<()> {
        let t = rig()?;
        t.fill(4);
        t.put("newer", "queued", 20, json!([]));
        t.put("older", "queued", 10, json!([]));
        assert!(t.pump().is_empty());
        t.runs.inner.lock().unwrap().jobs.remove("busy0");
        assert_eq!(t.pump(), ["older"]);
        // The trigger firing again, even after a restart of the loop, finds the slot taken.
        assert!(t.pump().is_empty() && t.pump().is_empty());
        assert_eq!(t.state("newer")["state"], "queued");
        t.runs.inner.lock().unwrap().jobs.remove("older");
        assert_eq!(t.pump(), ["newer"]);
        Ok(())
    }
    #[test]
    fn after_blocks_until_every_dependency_is_applied() -> Result<()> {
        let t = rig()?;
        t.put("dep", "review", 1, json!([]));
        t.put("late", "queued", 2, json!(["dep", "missing"]));
        assert!(t.pump().is_empty());
        t.put("dep", "applied", 1, json!([]));
        assert!(
            t.pump().is_empty(),
            "a dependency that does not exist never finishes"
        );
        t.put("late", "queued", 2, json!(["dep"]));
        assert_eq!(t.pump(), ["late"]);
        Ok(())
    }
    #[test]
    fn a_held_agent_waits_and_says_why() -> Result<()> {
        let mut t = rig()?;
        t.a.status = json!({"Claude":{"system":{"state":"signedIn","limits":[{"used":84.0}]}}});
        let q = json!({"id":t.key,"type":"run-start","text":"held","provider":"Claude","request":"req2"});
        t.runs.handle(&t.p, &t.a, &q, "")?;
        let r = t.runs.snapshot(&t.p)?.remove(0);
        assert_eq!(r["state"], "queued");
        assert!(s(&r["held"]).contains("84%"), "{r}");
        assert!(t.pump().is_empty());
        t.a.status = json!({"Claude":{"system":{"state":"signedIn","limits":[{"used":10.0}]}}});
        assert_eq!(t.pump(), [s(&r["id"])]);
        assert_eq!(t.state(s(&r["id"]))["held"], "");
        Ok(())
    }
    #[test]
    fn queued_runs_survive_a_restart() -> Result<()> {
        let t = rig()?;
        t.put("waits", "queued", 1, json!([]));
        let Rig { state, p, runs, .. } = t;
        drop(runs);
        let again = Runs::new(&state, &p, Arc::new(|_| {}))?;
        assert_eq!(again.snapshot(&p)?[0]["state"], "queued");
        assert!(again.take_dirty() && !again.take_dirty());
        Ok(())
    }
    #[test]
    fn plan_runs_escalate_once_per_rung_and_then_stop() {
        let mut r = json!({"plan":"pl","provider":"Claude","tier":"quick","attempt":0,"_session":"s1",
            "check":{"ok":false,"command":"make test","output":"ok line\nFAILED test_a\nok line"}});
        let first = escalate(&mut r).unwrap();
        assert_eq!(
            (first["text"].clone(), r["attempt"].clone()),
            (json!("Fix the check"), json!(1))
        );
        assert_eq!(r["_session"], "s1");
        let second = escalate(&mut r).unwrap();
        assert_eq!(
            (
                r["attempt"].clone(),
                r["tier"].clone(),
                r["_session"].clone()
            ),
            (json!(2), json!("standard"), json!(""))
        );
        assert_eq!(second["model"], "");
        let mut deep = json!({"plan":"pl","provider":"Claude","tier":"standard","attempt":1,"check":{"ok":false}});
        assert_eq!(escalate(&mut deep).unwrap()["model"], "opus");
        assert!(
            s(&second["text"]).contains("FAILED test_a") && !s(&second["text"]).contains("ok line")
        );
        assert!(escalate(&mut r).is_none());
        // Deep never goes up, a normal run and a passing check never escalate, and neither does a manual model.
        let deep = json!({"plan":"pl","tier":"deep","attempt":1,"check":{"ok":false}});
        for mut x in [
            deep,
            json!({"plan":"","tier":"quick","attempt":0,"check":{"ok":false}}),
            json!({"plan":"pl","tier":"quick","attempt":0,"check":{"ok":true}}),
            json!({"plan":"pl","tier":null,"attempt":1,"check":{"ok":false}}),
        ] {
            assert!(escalate(&mut x).is_none(), "{x}");
        }
    }
    #[test]
    fn check_output_is_cut_to_failing_lines_and_capped() {
        let long = "boring\n".repeat(500) + &"error: boom\n".repeat(500);
        let out = failing(&long);
        assert!(out.starts_with('…') && out.chars().count() <= 2001);
        assert_eq!(failing("a\nb"), "a\nb");
        assert_eq!(failing("a\nassert x == y\nb"), "assert x == y");
    }
    #[test]
    fn a_planner_starts_on_deep_and_copilot_refuses_to_plan() -> Result<()> {
        let t = rig()?;
        t.fill(4);
        let q = json!({"id":t.key,"type":"run-planner","text":"Create a resume website","provider":"Copilot","request":"p0"});
        assert!(t
            .runs
            .handle(&t.p, &t.a, &q, "")
            .unwrap_err()
            .to_string()
            .contains("Copilot can't plan"));
        let mut q = q;
        q["provider"] = json!("Claude");
        q["model"] = json!("haiku");
        t.runs.handle(&t.p, &t.a, &q, "")?;
        let r = t.runs.snapshot(&t.p)?.remove(0);
        assert_eq!(
            (r["planner"].clone(), r["tier"].clone()),
            (json!(true), json!("deep"))
        );
        let queued = t.state(s(&r["id"]));
        assert_eq!(queued["_queue"]["packet"]["model"], "opus");
        assert_eq!(queued["_queue"]["packet"]["type"], "run-start");
        Ok(())
    }
    #[test]
    fn run_plan_queues_one_run_per_card_with_mapped_after_and_built_prompts() -> Result<()> {
        let t = rig()?;
        t.put("planner", "answered", 1, json!([]));
        let mut planner = t.state("planner");
        planner["planner"] = json!(true);
        Runs::save(&mut t.runs.inner.lock().unwrap().db, &mut planner, None)?;
        let card = |id: u8, owns: &str, after: V, agent: &str| {
            json!({"id":id,"title":format!("Card {id}"),"brief":format!("Brief {id}."),
            "owns":[owns],"reads":["README.md"],"acceptance":"The check passes.","after":after,"tier":"quick","agent":agent})
        };
        let plan = json!({"goal":"Resume","decisions":["Plain HTML"],"check":"python3 scripts/check_site.py",
            "cards":[card(1,"index.html",json!([]),"Claude"),card(2,"styles.css",json!([1]),"Codex"),card(3,"app.js",json!([1]),"Claude")]});
        let mut q =
            json!({"id":t.key,"type":"run-plan","run":"planner","plan":plan,"useCheck":true});
        // The edited plan is checked again at the boundary.
        q["plan"]["cards"][2]["owns"] = json!(["styles.css"]);
        assert!(t.runs.run_plan(&t.p, &t.a, &q, "").is_err());
        q["plan"]["cards"][2]["owns"] = json!(["app.js"]);
        assert_eq!(
            t.runs.run_plan(&t.p, &t.a, &q, "")?,
            "python3 scripts/check_site.py"
        );
        assert!(t
            .runs
            .run_plan(&t.p, &t.a, &q, "")
            .unwrap_err()
            .to_string()
            .contains("already started"));
        let planner = t.state("planner");
        let ids: Vec<String> = list(&planner["workers"])
            .iter()
            .map(|x| s(x).to_string())
            .collect();
        assert_eq!(ids.len(), 3);
        let w: Vec<V> = ids.iter().map(|id| t.state(id)).collect();
        for r in &w {
            assert_eq!(
                (r["state"].clone(), r["plan"].clone(), r["tier"].clone()),
                (json!("queued"), json!("planner"), json!("quick"))
            );
            assert_eq!(r["_queue"]["check"], "python3 scripts/check_site.py");
        }
        assert_eq!(w[0]["after"], json!([]));
        assert_eq!(
            (w[1]["after"].clone(), w[2]["after"].clone()),
            (json!([ids[0]]), json!([ids[0]]))
        );
        // Codex is signed out in this rig, so its card moves to Claude, on Claude's Quick model.
        assert_eq!(
            (
                w[1]["provider"].clone(),
                w[1]["_queue"]["packet"]["model"].clone()
            ),
            (json!("Claude"), json!("haiku"))
        );
        assert_eq!(
            (w[0]["title"].clone(), w[0]["owns"].clone()),
            (json!("Card 1"), json!(["index.html"]))
        );
        assert_eq!(
            w[0]["goal"],
            "Brief 1.\n\nDecisions:\n- Plain HTML\n\nChange only:\n- index.html\n\nRead first:\n- README.md\n\nDone when: The check passes."
        );
        assert_eq!(t.pump(), [ids[0].clone()], "dependents wait");
        let mut first = t.state(&ids[0]);
        first["state"] = json!("applied");
        Runs::save(&mut t.runs.inner.lock().unwrap().db, &mut first, None)?;
        let mut started = t.pump();
        started.sort();
        let mut want = vec![ids[1].clone(), ids[2].clone()];
        want.sort();
        assert_eq!(started, want);
        Ok(())
    }
    #[test]
    fn only_plan_runs_get_a_scope_check() {
        let files = json!([{"path":"index.html"},{"path":"notes.txt"}]);
        let mut r = json!({"plan":"pl","owns":["index.html"],"files":files});
        scope(&mut r, "");
        assert_eq!(r["outOfScope"], json!(["notes.txt"]));
        let mut plain = json!({"plan":"","files":files});
        scope(&mut plain, "");
        assert!(plain.get("outOfScope").is_none());
    }
    #[test]
    fn four_identical_steps_in_this_turn_look_stuck() {
        let step = json!({"turn":0,"kind":"command","text":"Ran npm test"});
        let run = |state, n| json!({"state":state,"turns":[{}],"steps":vec![step.clone();n]});
        assert!(stuck(&run("working", 4)));
        assert!(!stuck(&run("working", 3)) && !stuck(&run("review", 4)));
        let mut mixed = run("working", 4);
        mixed["steps"][2]["text"] = json!("Ran ls");
        assert!(!stuck(&mixed));
        let mut old = run("working", 4);
        old["turns"] = json!([{}, {}]);
        assert!(!stuck(&old));
        let mut read = run("working", 4);
        read["steps"] = json!(vec![json!({"turn":0,"kind":"read","text":"Read a"}); 4]);
        assert!(!stuck(&read));
    }
}
