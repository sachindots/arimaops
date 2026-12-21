use crate::{
    accounts::*,
    artifacts, checks,
    common::*,
    companion::{Offer, Phone},
    copies, editor, monitor, review,
    runs::{self, Runs},
    storage::Store,
    trial::{self, Trial},
    voice::{self, Audio},
    workspace::{no_links, Projects},
};
use std::sync::mpsc;
pub struct Terminal {
    pub id: String,
    pub key: String,
    pub title: String,
    pub dir: PathBuf,
    pub argv: Vec<String>,
    pub env: Env,
    pub auth: bool,
}
pub enum Native {
    Dialog(V),
    Terminal(Terminal),
    Show(String),
    Hide,
    Preview(String),
    /// A file in a task's copy of the project: `root` is the copy, `path` the file in it.
    Page {
        run: String,
        file: String,
        root: PathBuf,
        path: PathBuf,
    },
}
pub type Host = Arc<dyn Fn(Native) -> Result<V> + Send + Sync>;
type Work = Box<dyn FnOnce(&mut Desk) + Send>;
#[derive(Clone)]
pub struct Client(mpsc::Sender<Work>);
impl Client {
    pub fn queue(&self, f: impl FnOnce(&mut Desk) + Send + 'static) {
        let _ = self.0.send(Box::new(f));
    }
    pub fn packet(&self, q: V) {
        self.queue(move |d| d.receive(q))
    }
    pub fn seed(&self) -> Result<V> {
        let (tx, rx) = mpsc::channel();
        self.queue(move |d| {
            let _ = tx.send(d.seed());
        });
        rx.recv_timeout(Duration::from_secs(60))?
    }
    pub fn close(&self) {
        let (tx, rx) = mpsc::channel();
        self.queue(move |d| {
            d.closed = true;
            for flag in d.reviews.values().chain(d.trial_stop.iter()) {
                flag.store(true, Ordering::Release)
            }
            d.audio.stop();
            if let Err(error) = d.flush() {
                eprintln!("Unable to save workspace changes on exit. {error:#}");
            }
            d.runs.close();
            d.phone.take();
            let _ = tx.send(());
        });
        let _ = rx.recv_timeout(Duration::from_secs(6));
    }
    pub fn ended(&self, id: String) {
        self.queue(move |d| {
            d.tabs.retain(|(key, _, _)| key != &id);
        })
    }
    pub fn blur(&self) {
        self.queue(|d| {
            let _ = d.audio.dictate(false, d.send.clone());
            let _ = d.audio.speak("", "", d.send.clone());
        });
    }
}
pub fn start(
    state: &Path,
    roots: &[PathBuf],
    send: Emit,
    host: Host,
    dot: bool,
    phone: &'static str,
) -> Result<Client> {
    let store = Store::open(state)?;
    let projects = Projects::new(&store.db, roots)?;
    let a = Accounts::new(state)?;
    let runs = Runs::new(state, &projects, send.clone())?;
    let (tx, rx) = mpsc::channel();
    let client = Client(tx);
    let mut desk = Desk {
        store,
        projects,
        a,
        runs,
        send,
        host,
        client: client.clone(),
        state: state.into(),
        rows: vec![],
        active: String::new(),
        listed: HashMap::new(),
        reviews: HashMap::new(),
        utilities: 0,
        tabs: vec![],
        trial: Trial::default(),
        trial_stop: None,
        audio: Audio::default(),
        phone: None,
        initial_phone: phone,
        dot,
        closed: false,
        scanned: Instant::now(),
        last: Instant::now(),
        updates: vec![],
    };
    thread::spawn(move || {
        while !desk.closed {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(task) => task(&mut desk),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                _ => {}
            }
            if desk.last.elapsed() >= Duration::from_millis(300) && !desk.updates.is_empty() {
                if let Err(e) = desk.flush() {
                    desk.emit(json!({"type":"error","message":e.to_string()}));
                    desk.last = Instant::now();
                }
            }
            // Held agents and finished dependencies change without a job ending, so re-check every few seconds too.
            let tick = desk.scanned.elapsed().as_secs() >= 4;
            if desk.runs.take_dirty() || tick {
                desk.runs.pump(&desk.projects, &desk.a)
            }
            if tick {
                desk.refresh()
            }
        }
        let _ = desk.flush();
    });
    Ok(client)
}
pub struct Desk {
    store: Store,
    projects: Projects,
    a: Accounts,
    runs: Runs,
    send: Emit,
    host: Host,
    client: Client,
    state: PathBuf,
    rows: Vec<V>,
    scanned: Instant,
    active: String,
    listed: HashMap<String, Vec<String>>,
    utilities: usize,
    reviews: HashMap<(String, String, String, String), Stop>,
    tabs: Vec<(String, String, String)>,
    trial: Trial,
    trial_stop: Option<Stop>,
    audio: Audio,
    phone: Option<Phone>,
    initial_phone: &'static str,
    dot: bool,
    closed: bool,
    last: Instant,
    updates: Vec<(String, V)>,
}
impl Desk {
    fn emit(&self, v: V) {
        (self.send)(v)
    }
    fn confirm(&self, title: &str, detail: &str, button: &str) -> Result<bool> {
        Ok((self.host)(Native::Dialog(
            json!({"title":title,"detail":detail,"button":button}),
        ))?["ok"]
            == true)
    }
    fn choose(&self, title: &str, filename: &str) -> Result<Option<PathBuf>> {
        let save = !filename.is_empty();
        let a = (self.host)(Native::Dialog(
            json!({"title":title,"detail":if save{format!("Choose a new file for {filename}. Enter an absolute path.")}else{"Type an absolute folder path.".into()},"button":if save{"Save"}else{"Choose"},"input":if save{"File path"}else{"Folder path"},"filename":filename}),
        ))?;
        if a["ok"] != true {
            return Ok(None);
        }
        let p = PathBuf::from(s(&a["value"]));
        ensure!(
            p.is_absolute() && !p.components().any(|x| x == std::path::Component::ParentDir),
            "Choose an absolute path."
        );
        no_links(&p)?;
        Ok(Some(p))
    }
    fn name(&self, k: &str) -> String {
        self.projects
            .items
            .iter()
            .find(|x| x.0 == k)
            .and_then(|x| x.1.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| s(&self.store.books[k]["title"]).to_string())
    }
    fn scan(&mut self) {
        self.rows = self.projects.scan();
        self.scanned = Instant::now();
        for row in &mut self.rows {
            let k = s(&row["id"]);
            if let Ok(root) = self.projects.root(k) {
                let allowed = self.runs.allowed(k, &root).unwrap_or(false);
                merge(
                    row,
                    json!({"agentsAllowed":allowed,"suggestedCheck":copies::suggest(&root)}),
                );
            }
        }
        self.board()
    }
    fn refresh(&mut self) {
        self.scan();
        self.emit(json!({"type":"feed","at":now(),"projects":self.rows}))
    }
    fn fallback(&mut self) -> Result<()> {
        if self.projects.items.is_empty()
            && !pairs(&self.store.books).any(|(k, _)| k.starts_with("research_"))
        {
            self.store.patch(
                "research_desk",
                &json!({"fields":{"title":"Research desk","mission":"Define your first question"}}),
            )?
        }
        Ok(())
    }
    fn seed(&mut self) -> Result<V> {
        self.flush()?;
        self.fallback()?;
        self.scan();
        let mut books = json!({});
        let mut history = json!({});
        for (k, b) in pairs(&self.store.books) {
            if self.projects.has(k) || k.starts_with("research_") {
                books[k] = b.clone()
            } else if b.get("ratings").is_some() || b.get("attempts").is_some() {
                history[k] = json!({"ratings":b.get("ratings").cloned().unwrap_or(json!({})),"attempts":list(&b["attempts"])})
            }
        }
        let mut agents = json!({});
        let mut providers = vec![];
        for name in NAMES {
            let ok = installed(name);
            agents[name] = json!(ok);
            if ok {
                providers.push(name)
            }
        }
        Ok(json!({
            "projects":self.rows, "at":now(), "notebooks":books, "history":history,
            "accounts":self.a.snapshot()?, "models":self.a.models, "agents":agents,
            "providers":providers, "workspaceControls":true, "mic":voice::configured().is_some(),
            "voice":which("espeak-ng").is_some(), "runs":self.runs.snapshot(&self.projects)?,
            "projectFolder":self.projects.parent
        }))
    }
    fn member(&mut self, k: &str, open: bool) -> Result<()> {
        self.fallback()?;
        self.scan();
        let book = if open {
            self.store.books.get(k).cloned().unwrap_or(json!({}))
        } else {
            V::Null
        };
        let fallback = self
            .rows
            .is_empty()
            .then(|| &self.store.books["research_desk"]);
        self.emit(json!({
            "type":"membership", "id":k, "at":now(), "projects":self.rows,
            "runs":self.runs.snapshot(&self.projects)?, "opened":open, "book":book, "fallback":fallback
        }));
        Ok(())
    }
    fn board(&self) {
        if let Some(p) = &self.phone {
            p.update(&self.rows, &self.store.books, self.scanned)
        }
    }
    fn record(&mut self, o: Offer, choice: &str) -> Result<bool> {
        if !o.current()
            || self.phone.as_ref().is_none_or(|p| p.mode != "decisions")
            || !matches!(choice, "Approve" | "Decline")
        {
            return Ok(false);
        }
        self.flush()?;
        let k = &o.key;
        if self.projects.has(k) {
            let row = monitor::scan(&self.projects.root(k)?);
            if row.error.is_some() || row.conflicts > 0 || row.version != o.version {
                return Ok(false);
            }
        } else if !k.starts_with("research_") || o.version != *k {
            return Ok(false);
        }
        let mut m = self.store.books[k]["meta"].clone();
        if m["request"] != o.request || o.request.is_empty() {
            return Ok(false);
        }
        m["decision"] = json!(format!("{choice} · {}", o.request));
        m["request"] = json!("");
        self.store.patch(k, &json!({"fields":{"meta":m}}))?;
        self.emit(json!({"type":"decision","id":k,"request":o.request,"meta":m}));
        self.board();
        Ok(true)
    }
    fn phone(&mut self, mode: &str) -> Result<()> {
        ensure!(
            matches!(mode, "off" | "status" | "decisions"),
            "Unknown phone mode."
        );
        if mode == "off" {
            self.phone = None
        } else if self.phone.is_none() {
            let decisions = mode == "decisions";
            let password = token() + &token()[..8];
            let title = if decisions {
                "Share board decisions?"
            } else {
                "Share read-only status?"
            };
            let what = if decisions {
                "The phone can read pending requests and record board decisions. Decisions cannot run agents or edit files."
            } else {
                "The phone can only see status and counts."
            };
            let message = format!("Serve project names and status on 127.0.0.1:7463. {what} \
                Use a private Tailscale Serve HTTPS address. New projects also appear while connected.\n\n\
                Username · dot\nPassword · {password}\n\nSave this password before continuing.");
            if self.confirm(title, &message, "Start sharing")? {
                let client = self.client.clone();
                let record: crate::companion::Record = Arc::new(move |offer, choice| {
                    let (tx, rx) = mpsc::channel();
                    let start = Instant::now();
                    client.queue(move |desk| {
                        if start.elapsed().as_secs() < 4 {
                            let _ = tx.send(desk.record(offer, &choice).unwrap_or(false));
                        }
                    });
                    rx.recv_timeout(Duration::from_secs(18)).unwrap_or(false)
                });
                self.phone = Some(Phone::start(7463, &password, decisions.then_some(record))?);
                self.board();
            }
        }
        self.emit(
            json!({"type":"phone","mode":self.phone.as_ref().map(|p|p.mode).unwrap_or("off")}),
        );
        Ok(())
    }
    fn flush(&mut self) -> Result<()> {
        while let Some((k, d)) = self.updates.first() {
            self.store
                .patch(k, d)
                .context("Unsaved local changes. Check workspace storage.")?;
            self.updates.remove(0);
        }
        self.board();
        Ok(())
    }
    fn patch(&mut self, k: &str, q: &V) -> Result<()> {
        let data = &q["data"];
        Store::validate_patch(data)?;
        let meta = data["fields"].get("meta").is_some();
        if meta {
            self.flush()?;
            let empty = json!({});
            let latest = self.store.books[k].get("meta").unwrap_or(&empty);
            if latest != data.get("previousMeta").unwrap_or(&empty) {
                self.emit(json!({"type":"meta-sync","id":k,"meta":latest}));
                return Ok(());
            }
        }
        self.updates.push((k.into(), data.clone()));
        self.last = Instant::now();
        if meta || q["urgent"] == true || self.updates.len() >= 50 {
            self.flush()?
        }
        Ok(())
    }
    fn accounts(&self, error: &str) {
        if let Ok(snapshot) = self.a.snapshot() {
            self.emit(json!({"type":"accounts","data":snapshot,"error":error}))
        }
    }
    fn inspect(&mut self, n: &str, id: &str, limits: bool) -> Result<()> {
        if self.a.status[n][id]["checking"] == true {
            return Ok(());
        }
        let e = self.a.environment(n, id)?;
        self.a.status[n][id]["checking"] = json!(true);
        let (n, id, client) = (n.to_string(), id.to_string(), self.client.clone());
        thread::spawn(move || {
            let mut row = inspect(&n, &e, limits);
            let catalog = (n == "Copilot" && !limits && row["state"] == "signedIn")
                .then(|| (id.clone(), row["checked"].clone()));
            let update = client.clone();
            let loading = catalog.is_some();
            client.queue(move |d| {
                if d.a.label(&n, &id).is_err() {
                    return;
                }
                if id == "system" && !limits {
                    d.a.versions[&n] = row["version"].take();
                }
                row.as_object_mut().unwrap().remove("version");
                let status = &mut d.a.status[&n][&id];
                if n == "Copilot"
                    && !limits
                    && (row["state"] != "signedIn"
                        || status["login"] != row["login"]
                        || status["authType"] != row["authType"])
                {
                    *status = json!({"catalog":models("Copilot", None)});
                    if id == "system" {
                        d.a.models["Copilot"] = status["catalog"].clone();
                        d.emit(json!({"type":"models","data":d.a.models}));
                    }
                }
                if n == "Copilot" && !limits {
                    row["modelsLoading"] = json!(loading);
                }
                merge(&mut d.a.status[&n][&id], row);
                d.accounts("")
            });
            // Publish sign-in immediately. A slow model lookup must never update
            // the catalog of a later login or bring back a forgotten profile.
            if let Some((id, checked)) = catalog {
                let rows = models("Copilot", Some(&e));
                update.queue(move |d| {
                    let profile = &d.a.status["Copilot"][&id];
                    if profile["checked"] != checked
                        || profile["state"] != "signedIn"
                        || d.a.label("Copilot", &id).is_err()
                    {
                        return;
                    }
                    d.a.status["Copilot"][&id]["modelsLoading"] = json!(false);
                    d.a.status["Copilot"][&id]["catalog"] = rows.clone();
                    if id == "system" {
                        d.a.models["Copilot"] = rows;
                        d.emit(json!({"type":"models","data":d.a.models}))
                    }
                    d.accounts("");
                });
            }
        });
        Ok(())
    }
    fn probes(&mut self) -> Result<()> {
        for (n, id, _) in self.a.profiles()? {
            if self.inspect(&n, &id, false).is_err() {
                self.a.status[&n][&id] = json!({"state":"unknown"})
            }
            if id == "system" && !matches!(n.as_str(), "Claude" | "Copilot") && installed(&n) {
                self.a.status[&n][&id]["modelsLoading"] = json!(true);
                let client = self.client.clone();
                thread::spawn(move || {
                    let rows = models(&n, Some(&env::vars().collect()));
                    client.queue(move |d| {
                        d.a.status[&n]["system"]["modelsLoading"] = json!(false);
                        d.accounts("");
                        d.a.models[n] = rows;
                        d.emit(json!({"type":"models","data":d.a.models}))
                    })
                });
            }
        }
        self.accounts("");
        self.emit(json!({"type":"models","data":self.a.models}));
        Ok(())
    }
    fn account(&mut self, k: &str, q: &V) -> Result<()> {
        let (n, id, op) = (s(&q["provider"]), s(&q["profile"]), s(&q["op"]));
        let method = q["method"].as_str().unwrap_or("browser");
        if op == "refresh" {
            return self.probes();
        }
        if op == "model" {
            self.a
                .set_model(k, n, q["model"].as_str().context("Invalid model.")?)?;
            self.accounts("");
            return Ok(());
        }
        if op == "limits" && n == "Copilot" && matches!(id, "" | "system") && which("gh").is_some()
        {
            ensure!(!self.a.blocked, "Network access is blocked.");
            let prompt = "Asks GitHub for your Copilot quota with your GitHub CLI login. No project or chat text is sent.";
            if self.a.copilot["checking"] != true
                && self.confirm("Read usage for GitHub Copilot?", prompt, "Read usage")?
            {
                self.a.copilot["checking"] = json!(true);
                let client = self.client.clone();
                thread::spawn(move || {
                    let v = copilot();
                    client.queue(move |d| {
                        d.a.copilot = v;
                        d.accounts("")
                    });
                });
            }
            self.accounts("");
            return Ok(());
        }
        tool(n)?;
        if op == "add" {
            let label = s(&q["label"]).trim();
            let args = login(n, method)?;
            ensure!(
                !self.a.blocked && installed(n),
                "Check network access and the CLI installation."
            );
            self.a.validate_label(n, label)?;
            let detail=format!("The CLI will store its login in a private profile. Your system login stays unchanged.\n\n{} {}",tool(n)?,args.join(" "));
            if self.confirm(
                &format!("Connect {n} · {label}?"),
                &detail,
                "Create and sign in",
            )? {
                let id = self.a.add(n, label)?;
                self.auth(n, &id, args, "Sign in")?
            }
            return Ok(());
        }
        let label = self.a.label(n, id)?;
        ensure!(
            op == "check" || self.a.status[n][id]["checking"] != true,
            "Wait for the account check to finish."
        );
        if matches!(op, "limits" | "native-usage" | "default") {
            self.a.require(n, id)?;
        }
        match op {
            "check" => self.inspect(n, id, false)?,
            "default" => {
                ensure!(
                    !self
                        .tabs
                        .iter()
                        .any(|(_, key, agent)| key == k && agent == n),
                    "Exit the agent terminal first."
                );
                let old = self.a.selected(k, n)?;
                let title = format!("Switch {n} accounts for {}?", self.name(k));
                let detail = format!(
                    "{} → {label}\nThis changes the default for new requests and agent terminals.",
                    self.a.label(n, &old)?
                );
                if old != id && self.confirm(&title, &detail, "Switch account")? {
                    self.a.choose(k, n, id)?
                }
            }
            "limits" if n != "Claude" => {
                let prompt="The CLI may contact its provider for subscription limits. No project or chat text is supplied.";
                if self.confirm(
                    &format!("Read usage for {n} · {label}?"),
                    prompt,
                    "Read usage",
                )? {
                    self.inspect(n, id, true)?
                }
            }
            "forget" | "login" | "logout" | "native-usage" => {
                ensure!(
                    !self.runs.working(None)
                        && self.reviews.is_empty()
                        && self.trial_stop.is_none()
                        && !self.tabs.iter().any(|x| x.2 == n),
                    "Finish running requests and close this provider’s agent terminals first."
                );
                if op == "forget" {
                    let prompt =
                        "This removes the listing and preserves CLI data and chat history.";
                    if self.confirm(&format!("Remove {n} · {label}?"), prompt, "Remove profile")? {
                        self.a.forget(n, id)?
                    }
                } else if op == "logout" && n == "Copilot" {
                    let e = self.a.environment(n, id)?;
                    let detail = "Remove the active Copilot login from the credential store. Other programs using this login may be affected.";
                    if self.confirm(
                        &format!("Sign out · Copilot · {label}?"),
                        detail,
                        "Sign out",
                    )? {
                        self.a.status[n][id]["checking"] = json!(true);
                        let (client, id) = (self.client.clone(), id.to_owned());
                        thread::spawn(move || {
                            let result = crate::copilot::rpc(&e, "account.logoutCurrent");
                            client.queue(move |d| {
                                d.a.status["Copilot"][&id] = json!({"state":"unchecked"});
                                let message = match result {
                                    Ok(V::Bool(true)) => "",
                                    Ok(_) => "Sign out at the source of the GitHub login.",
                                    Err(_) => "Copilot could not confirm sign-out. Check your GitHub login.",
                                };
                                let _ = d.inspect("Copilot", &id, false);
                                d.accounts(message);
                            });
                        });
                    }
                } else {
                    ensure!(
                        self.a.status[n][id]["state"] != "keyringBlocked",
                        "Unlock the desktop keyring first."
                    );
                    ensure!(
                        op != "login" || !self.a.blocked,
                        "Network access is blocked."
                    );
                    let (title, args) = match op {
                        "login" => ("Sign in", login(n, method)?),
                        "logout" => (
                            "Sign out",
                            if n == "Claude" {
                                vec!["auth".into(), "logout".into()]
                            } else {
                                vec!["logout".into()]
                            },
                        ),
                        _ => {
                            ensure!(
                                matches!(n, "Claude" | "Antigravity"),
                                "Use Read limits for this provider."
                            );
                            (
                                "View usage",
                                if n == "Antigravity" {
                                    vec!["usage".into()]
                                } else {
                                    vec![]
                                },
                            )
                        }
                    };
                    let prompt=format!("System login changes can affect other programs. No chat or project text is passed. \
                        The CLI may connect to its provider.\n\n{} {}",tool(n)?,args.join(" "));
                    if self.confirm(&format!("{title} · {n} · {label}?"), &prompt, title)? {
                        self.auth(n, id, args, title)?
                    }
                }
            }
            _ => bail!("Unsupported account action."),
        }
        self.accounts("");
        Ok(())
    }
    fn auth(&mut self, n: &str, id: &str, args: Vec<String>, title: &str) -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let env = agent_env(self.a.environment(n, id)?);
        let mut argv = vec![executable(n, &env)?.display().to_string()];
        argv.extend(args);
        self.a.status[n][id] = json!({"state":"unchecked","checking":true});
        self.accounts("");
        let result = (self.host)(Native::Terminal(Terminal {
            id: token(),
            key: String::new(),
            title: format!("{title} · {n} · {}", self.a.label(n, id)?),
            dir: tmp.path().into(),
            argv,
            env,
            auth: true,
        }));
        self.a.status[n][id] = json!({"state":"unchecked"});
        self.inspect(n, id, false)?;
        result?;
        Ok(())
    }

    fn utility(&mut self, k: &str, q: &V) -> Result<()> {
        ensure!(
            self.utilities < 3,
            "Wait for another import or tool to finish."
        );
        let op = if q["type"] == "mcp" {
            let op = crate::mcp::Operation::prepare(q)?;
            if !self.confirm("Approve this MCP operation?", &op.detail, "Approve once")? {
                bail!("Cancelled. No server contacted.")
            }
            Some(op)
        } else {
            None
        };
        let mut event = json!({"type":"utility","id":k,"ticket":q["ticket"]});
        let client = self.client.clone();
        self.utilities += 1;
        let input = if op.is_none() { q.clone() } else { V::Null };
        thread::spawn(move || {
            let result = match op {
                Some(m) => m.execute(),
                None => crate::documents::read(&input),
            };
            match result {
                Ok(data) => event["result"] = data,
                Err(e) => event["error"] = json!(limit(&e.to_string(), 600)),
            }
            client.queue(move |d| {
                d.utilities -= 1;
                d.emit(event)
            });
        });
        Ok(())
    }
    fn review(&mut self, k: &str, q: &V) -> Result<()> {
        ensure!(
            self.active == k
                && self.reviews.len() + list(&q["to"]).len() + usize::from(q["judge"].is_string())
                    <= 6,
            "Check the active project and the six review slots."
        );
        let book = &self.store.books[k];
        let (mut event, requests, mut details) = review::prepare(q, book, &self.a)?;
        let judge = if let Some(name) = q["judge"].as_str() {
            ensure!(
                requests.len() >= 2 && matches!(name, "Codex" | "Antigravity" | "Copilot"),
                "Select a judge with readable usage limits."
            );
            let request = requests
                .iter()
                .find(|r| r.provider == name)
                .context("Choose a judge among the reviewers.")?
                .clone();
            event["judge"] = json!(name);
            details=format!("Automatic judge · {name}\nAfter all agents finish, check {name} usage. If below the reserve threshold, send this question and all answers to {name} for one additional combined review. You can stop the judge before dispatch.\n\n{details}");
            Some(request)
        } else {
            None
        };
        let names = list(&q["to"]).iter().map(s).collect::<Vec<_>>().join(", ");
        if !self.confirm(
            if judge.is_some() {
                "Send and automatically judge replies?"
            } else {
                "Send this exact prompt?"
            },
            &format!("{} / {details}", self.name(k)),
            &format!("Send to {names}"),
        )? {
            self.emit(json!({"type":"dismiss","id":k}));
            return Ok(());
        }
        let delta = review::pending(review::chat(book, q)?, &event);
        let sid = s(&q["session"]);
        let batch = s(&q["batch"]);
        self.store.reserve(k, sid, batch)?;
        self.store.patch(k, &delta)?;
        self.emit(event);
        let (tx, rx) = mpsc::channel();
        let count = requests.len();
        let judging = judge.is_some();
        if let Some(request) = judge {
            let key = (
                k.to_owned(),
                sid.to_owned(),
                batch.to_owned(),
                "Judge".into(),
            );
            let stop = Stop::default();
            self.reviews.insert(key.clone(), stop.clone());
            let client = self.client.clone();
            let question = s(&q["body"]).to_owned();
            let mut answer =
                json!({"type":"answer","provider":"Judge","id":k,"session":sid,"batch":batch});
            thread::spawn(move || {
                let outcome = review::combined(request, question, count, rx, &stop);
                let (status, text) = if stop.load(Ordering::Acquire) {
                    (
                        "cancelled",
                        "Judge stopped. Already sent text cannot be recalled.".into(),
                    )
                } else {
                    match outcome {
                        Ok(t) => ("done", t),
                        Err(e) => ("failed", e.to_string()),
                    }
                };
                merge(&mut answer, json!({"status":status,"text":text}));
                client.queue(move |d| {
                    d.reviews.remove(&key);
                    d.emit(answer)
                });
            });
        }
        for request in requests {
            let ack = judging.then(|| tx.clone());
            let n = request.provider.clone();
            let key = (k.to_string(), sid.to_string(), batch.to_string(), n.clone());
            let stop = Stop::default();
            self.reviews.insert(key.clone(), stop.clone());
            let client = self.client.clone();
            let send = self.send.clone();
            let body = s(&q["body"]).to_owned();
            let mut event =
                json!({"id":k,"session":sid,"batch":batch,"provider":n,"type":"stream"});
            thread::spawn(move || {
                let answer = request.measured(&body, &stop, |part| {
                    event["text"] = json!(part);
                    send(event.clone())
                });
                let mut usage = V::Null;
                let (status, text) = if stop.load(Ordering::Acquire) {
                    (
                        "cancelled",
                        "Stopped locally. Already sent text cannot be recalled.".into(),
                    )
                } else {
                    match answer {
                        Ok((t, u)) => {
                            usage = u;
                            ("done", t)
                        }
                        Err(e) => ("failed", e.to_string()),
                    }
                };
                merge(
                    &mut event,
                    json!({"type":"answer","status":status,"text":text,"usage":usage}),
                );
                client.queue(move |desk| {
                    desk.reviews.remove(&key);
                    let success = status == "done";
                    desk.emit(event);
                    if let Some(tx) = ack {
                        let _ = tx.send((n, success.then_some(text)));
                    }
                });
            });
        }
        Ok(())
    }
    fn exercise(&mut self, k: &str, q: &V) -> Result<()> {
        ensure!(self.trial_stop.is_none(), "A trial is already running.");
        if let Some(key) = q["accept"].as_str().filter(|x| !x.is_empty()) {
            let v = self.trial.accept(key)?;
            self.proof(Ok(v));
            return Ok(());
        }
        self.trial = Trial::default();
        let n = s(&q["provider"]);
        if n.is_empty() {
            let result = self.trial.run(None);
            self.proof(result);
            return Ok(());
        }
        ensure!(
            matches!(n, "Claude" | "Codex" | "Copilot"),
            "Choose Claude, Codex or Copilot."
        );
        let id = self.a.selected(k, n)?;
        let e = self.a.require(n, &id)?;
        if !self.confirm(
            &format!("Request a CSV fix from {n} · {}?", self.a.label(n, &id)?),
            &trial::brief(),
            "Send request",
        )? {
            self.emit(json!({"type":"exercise","status":"idle"}));
            return Ok(());
        }
        self.store.reserve(k, "trial", s(&q["batch"]))?;
        let stop = Stop::default();
        self.trial_stop = Some(stop.clone());
        let client = self.client.clone();
        let request = review::Request {
            provider: n.into(),
            env: e,
            model: String::new(),
            effort: String::new(),
        };
        thread::spawn(move || {
            let result = request.run(&trial::brief(), &stop, |_| {});
            client.queue(move |d| {
                d.trial_stop = None;
                let result = result.and_then(|text| d.trial.run(Some(&text)));
                d.proof(result);
            });
        });
        Ok(())
    }
    fn proof(&self, result: Result<V>) {
        let mut event =
            result.unwrap_or_else(|e| json!({"status":"blocked","error":e.to_string()}));
        event["type"] = json!("exercise");
        self.emit(event)
    }
    fn terminal(&mut self, k: &str, n: &str, new: bool) -> Result<()> {
        ensure!(self.active == k, "Select this project first.");
        let dir = if self.projects.has(k) {
            self.projects.root(k)?
        } else {
            let p = self.state.join("research").join(k);
            no_links(&p)?;
            private(&p)?;
            p
        };
        let tabs: Vec<_> = self.tabs.iter().filter(|x| x.1 == k).collect();
        if !new {
            if let Some(t) = tabs.iter().rev().find(|x| n.is_empty() || x.2 == n) {
                (self.host)(Native::Show(t.0.clone()))?;
                return Ok(());
            }
        }
        ensure!(
            tabs.len() < 6,
            "Six shells already open. Type exit in one to close it."
        );
        let (argv, env, title) = if !n.is_empty() {
            ensure!(
                !tabs.iter().any(|x| !x.2.is_empty()),
                "Exit the previous agent terminal first."
            );
            let id = self.a.selected(k, n)?;
            let e = self.a.environment(n, &id)?;
            let exe = executable(n, &e)?;
            if !self.confirm(&format!("Open {n} in this project?"),&format!("Start the native CLI in {}. Account · {}. It can read and change files, run commands and send data with normal user permissions. No chat or draft is forwarded.",dir.display(),self.a.label(n,&id)?),&format!("Open {n}"))?{return Ok(())}
            (vec![exe.display().to_string()], e, n.to_string())
        } else {
            (
                vec![env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into())],
                env::vars().collect(),
                format!("Shell {}", tabs.len() + 1),
            )
        };
        let id = token();
        (self.host)(Native::Terminal(Terminal {
            id: id.clone(),
            key: k.into(),
            dir,
            env,
            argv,
            title,
            auth: false,
        }))?;
        self.tabs.push((id, k.into(), n.into()));
        Ok(())
    }
    fn edit(&mut self, k: &str, q: &V) -> Result<()> {
        let agent = q["type"] == "check-edit";
        let n = s(&q["path"]);
        let base = s(&q["base"]);
        let root = self.projects.root(k)?;
        ensure!(
            self.active == k
                && (agent || self.listed.get(k).is_some_and(|v| v.iter().any(|x| x == n))),
            "Choose an indexed file."
        );
        let mut proof = None;
        let mut verification = "Syntax only".to_string();
        let text = if agent {
            let c = review::chat(&self.store.books[k], q)?;
            let task = &c["task"];
            ensure!(
                task["path"] == n && task["base"] == base,
                "The original file selection is unavailable."
            );
            let m = list(&c["messages"])
                .iter()
                .find(|m| {
                    m["batch"] == q["batch"]
                        && m["status"] == "done"
                        && m["manual"] != true
                        && tool(s(&m["by"])).is_ok()
                })
                .context("No matching answer.")?;
            let before = editor::read(&root, n)?;
            ensure!(hash(&before) == base, "Original file changed.");
            let text = editor::candidate(n, &before, s(&m["text"]))?;
            let rule = &task["rule"];
            match s(&rule["kind"]) {
                "json" if n.ends_with(".json") => {
                    verification = checks::json_check(&before, &text, rule)?
                }
                "unittest" if n.ends_with(".py") && !n.starts_with("tests/") => {
                    ensure!(self.confirm("Run the isolated Python regression check?","Run trusted tests in Bubblewrap on each version, without the network or live project. The diff needs separate approval.","Run isolated checks")?,"Check cancelled.");
                    let (files, report) = checks::python(&root, n, base, &text)?;
                    proof = Some(files);
                    verification = report;
                }
                "" => {}
                _ => bail!("Invalid regression check."),
            }
            text
        } else {
            q["text"].as_str().context("Use text.")?.to_owned()
        };
        let diff = editor::proposal(&root, n, base, &text)?;
        let digest = hash(&text);
        let detail = if agent {
            format!("{verification}\nVerified SHA-256 · {digest}\n\n{diff}")
        } else {
            diff
        };
        ensure!(
            self.confirm(&format!("Save changes to {n}?"), &detail, "Save file")?,
            "Save cancelled. Your draft is still open."
        );
        self.projects.root(k)?;
        if let Some(files) = proof {
            ensure!(
                checks::snapshot(&root)? == files,
                "Tested sources changed during review."
            )
        }
        editor::save(&root, n, base, &text)?;
        if agent {
            self.emit(json!({"type":"checked-edit","id":k,"path":n,"error":null,"session":q["session"],"batch":q["batch"],"digest":digest,"verification":verification}))
        } else {
            self.emit(json!({"type":"edited","id":k,"path":n,"error":null,"readId":q["readId"],"text":text,"digest":digest}))
        }
        self.refresh();
        Ok(())
    }
    fn action(&mut self, q: &V) -> Result<()> {
        let k = valid(s(&q["id"]))?;
        let op = s(&q["type"]);
        ensure!(
            self.projects.has(k) || k.starts_with("research_") && k.len() < 70 && !k.contains('-'),
            "Invalid project."
        );
        if op == "patch" {
            return self.patch(k, q);
        }
        if !self.updates.is_empty() {
            self.flush()?
        }
        if matches!(
            op,
            "edit" | "check-edit" | "new-file" | "run-apply" | "run-undo" | "run-commit"
        ) {
            ensure!(
                !self.tabs.iter().any(|x| x.1 == k && !x.2.is_empty()),
                "Exit the project agent terminal before saving managed edits."
            )
        }
        match op {
            "ready" => {
                if self.dot {
                    self.emit(json!({"type":"dot"}));
                    self.dot = false
                }
                self.probes()?;
                let mode = self.initial_phone;
                self.initial_phone = "";
                if !mode.is_empty() {
                    self.phone(mode)?
                } else {
                    self.emit(json!({"type":"phone","mode":self.phone.as_ref().map(|p|p.mode).unwrap_or("off")}))
                }
            }
            "focus" => {
                if self.active != k {
                    self.active = k.into();
                    (self.host)(Native::Hide)?;
                }
            }
            "account" => self.account(k, q)?,
            "phone" => self.phone(s(&q["mode"]))?,
            "pick-folder" => {
                if let Some(p) = self.choose("Choose a folder for new projects", "")? {
                    self.emit(json!({"type":"folder","path":p}))
                }
            }
            "open-project" | "init-project" | "create-project" => {
                let init = op == "init-project";
                let chosen = if op == "create-project" {
                    None
                } else {
                    let Some(path) = self.choose(
                        if init {
                            "Choose an empty folder"
                        } else {
                            "Open a trusted Git repository"
                        },
                        "",
                    )?
                    else {
                        return Ok(());
                    };
                    if init {
                        fs::create_dir_all(&path)?
                    }
                    Some(path)
                };
                self.emit(json!({"type":"opening","active":true}));
                let result = if let Some(root) = chosen {
                    self.projects.attach(&self.store.db, root, init)
                } else {
                    self.projects
                        .create(&self.store.db, s(&q["name"]), s(&q["folder"]))
                };
                self.emit(json!({"type":"opening","active":false}));
                self.member(&result?, true)?
            }
            "disconnect-project" => {
                ensure!(
                    self.projects.has(k)
                        && !self.runs.working(Some(k))
                        && !self.tabs.iter().any(|x| x.1 == k)
                        && !self.reviews.keys().any(|x| x.0 == k)
                        && self.trial_stop.is_none(),
                    "Finish tasks and reviews and exit terminals before disconnecting."
                );
                let message = format!("Remove {} from ArimaOps. Files, conversations and notes stay on this computer.", self.name(k));
                if self.confirm("Disconnect project?", &message, "Disconnect")? {
                    self.projects.detach(&self.store.db, k)?;
                    self.listed.remove(k);
                    self.member(k, false)?;
                }
            }
            "run-plan" => {
                let old = s(&self.store.books[k]["check"]).to_string();
                let check = self.runs.run_plan(&self.projects, &self.a, q, &old)?;
                if check != old {
                    self.store.patch(k, &json!({"fields":{"check":check}}))?;
                    self.emit(json!({"type":"check-set","id":k,"check":check}));
                }
            }
            x if x == "allow-agents" || x.starts_with("run-") => {
                self.runs
                    .handle(&self.projects, &self.a, q, s(&self.store.books[k]["check"]))?;
                if matches!(op, "run-apply" | "run-undo" | "run-commit") {
                    self.refresh()
                }
            }
            "tree" => {
                let mut paths = editor::files(&self.projects.root(k)?)?;
                let count = paths.len();
                paths.truncate(4000);
                self.emit(json!({"type":"tree","id":k,"files":paths,"count":count}));
                self.listed.insert(k.into(), paths);
            }
            "read" | "diff" => {
                let n = s(&q["path"]);
                ensure!(
                    self.listed.get(k).is_some_and(|v| v.iter().any(|x| x == n)),
                    "Select a listed source file."
                );
                let root = self.projects.root(k)?;
                if op == "read" {
                    let text = editor::read(&root, n)?;
                    self.emit(json!({"type":op,"id":k,"readId":q["readId"],"path":n,"reading":false,"digest":hash(&text),"text":text}))
                } else {
                    self.emit(json!({"type":op,"id":k,"readId":q["readId"],"diff":editor::head(&root,n)?}))
                }
            }
            "new-file" => {
                let n = s(&q["path"]);
                ensure!(self.active == k, "Choose an open project.");
                if self.confirm(
                    "Create empty file?",
                    &format!(
                        "{} / {n}\nExisting files will never be replaced.",
                        self.name(k)
                    ),
                    "Create file",
                )? {
                    editor::create(&self.projects.root(k)?, n)?;
                    self.listed.entry(k.into()).or_default().push(n.into());
                    self.emit(json!({"type":"created","id":k,"path":n}));
                    self.refresh()
                }
            }
            "edit" | "check-edit" => self.edit(k, q)?,
            "export" | "save-artifact" => {
                ensure!(self.active == k, "Return to the original project.");
                let b = &self.store.books[k];
                let (name, text) = if op == "save-artifact" {
                    artifacts::artifact(b, q)?
                } else {
                    let sources = s(&b["sources"]);
                    let body = format!(
                        "# {}\n\n{}{}\n",
                        self.name(k),
                        s(&b["report"]),
                        if sources.is_empty() {
                            String::new()
                        } else {
                            format!("\n\n## Sources and notes\n\n{sources}")
                        }
                    );
                    ensure!(q["body"] == body, "Report changed. Review again.");
                    ("Research-report.md".into(), body)
                };
                if let Some(p) = self.choose("Save as a new file", &name)? {
                    artifacts::export(&p, &text)?;
                    if op == "save-artifact" {
                        self.emit(json!({"type":"artifact-saved","id":k,"session":q["session"],"batch":q["batch"],"provider":q["provider"]}))
                    }
                }
            }
            "document" | "mcp" => self.utility(k, q)?,
            "review" => self.review(k, q)?,
            "stop" => {
                if let Some(flag) = self.reviews.get(&(
                    k.into(),
                    s(&q["session"]).into(),
                    s(&q["batch"]).into(),
                    s(&q["provider"]).into(),
                )) {
                    flag.store(true, Ordering::Release)
                }
            }
            "exercise" => self.exercise(k, q)?,
            "stop-trial" => {
                if let Some(stop) = &self.trial_stop {
                    stop.store(true, Ordering::Release)
                }
            }
            "dictate" => self.audio.dictate(q["start"] == true, self.send.clone())?,
            "speech" => self
                .audio
                .speak(s(&q["text"]), s(&q["lang"]), self.send.clone())?,
            "terminal" => self.terminal(k, "", false)?,
            "agent-terminal" => self.terminal(k, s(&q["agent"]), false)?,
            "hide-terminal" => {
                if self.active == k {
                    (self.host)(Native::Hide)?;
                }
            }
            "preview" => {
                let url = s(&q["url"]);
                ensure!(
                    preview(url),
                    "Enter a local HTTP address such as http://localhost:5173"
                );
                (self.host)(Native::Preview(url.into()))?;
            }
            "page-preview" => {
                let (run, file) = (s(&q["run"]).to_string(), s(&q["file"]).to_string());
                let (root, path) = runs::page(&self.state, &run, &file)?;
                (self.host)(Native::Page {
                    run,
                    file,
                    root,
                    path,
                })?;
            }
            _ => bail!("Unknown workspace action."),
        }
        Ok(())
    }
    pub fn new_shell(&mut self, k: &str) {
        if let Err(e) = self.terminal(k, "", true) {
            self.emit(json!({"type":"error","message":e.to_string()}))
        }
    }
    fn receive(&mut self, q: V) {
        if let Err(e) = self.action(&q) {
            let message = limit(&e.to_string(), 300);
            match s(&q["type"]) {
                "document" | "mcp" => self.emit(
                    json!({"type":"utility","id":q["id"],"ticket":q["ticket"],"error":message}),
                ),
                "account" => self.accounts(&message),
                "exercise" => self.proof(Err(e)),
                "edit" | "check-edit" => self.emit(json!({
                    "type":if q["type"]=="edit" { "edited" } else { "checked-edit" },
                    "id":q["id"], "session":q["session"], "batch":q["batch"],
                    "path":q["path"], "error":message
                })),
                _ => self.emit(json!({
                    "type":"error", "id":q["id"], "readId":q["readId"],
                    "run":q["run"], "request":q["request"], "message":message
                })),
            }
        }
    }
}
pub fn preview(t: &str) -> bool {
    !t.chars().any(|c| c <= ' ' || c == '\\')
        && regex::Regex::new(r"^https?://(localhost|127\.0\.0\.1|\[::1\])(:[0-9]{1,5})?([/?#]|$)")
            .unwrap()
            .is_match(t)
        && url::Url::parse(t).is_ok_and(|u| u.port() != Some(0))
}
pub fn html(seed: &V) -> String {
    let data = seed
        .to_string()
        .replace('<', "\\u003c")
        .replace('&', "\\u0026");
    crate::page("desktop", &data).replacen(
        "script-src 'unsafe-inline' file:",
        "script-src 'unsafe-inline'",
        1,
    )
}
#[test]
fn boundaries() {
    assert!(preview("http://localhost:3000"));
    for url in [
        "file:///etc",
        "https://localhost@x",
        "http://127.0.0.1.evil",
        "http://[::1]:0",
        "http://localhost\\bad",
    ] {
        assert!(!preview(url))
    }
    assert!(!html(&json!({"name":"</script><img evil>"})).contains("<img evil>"));
}

#[cfg(test)]
impl Desk {
    pub fn enable_test_providers(&mut self) {
        self.a.blocked = false;
    }
}
#[cfg(test)]
#[path = "../tests/support/host.rs"]
mod host;

#[test]
fn desktop_controls() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path().join("test-repo");
    fs::create_dir(&root)?;
    crate::workspace::initialize(&root, false)?;
    let page = temp.path().join("desktop.html");
    for projects in [json!([monitor::scan(&root)]), json!([])] {
        let mut profiles = NAMES
            .iter()
            .map(|name| {
                json!({
                    "provider":name, "label":"System","id":"system","state":"signedIn"
                })
            })
            .collect::<Vec<_>>();
        profiles.push(
            json!({"provider":"Codex","label":"Personal","id":"personal","state":"signedIn"}),
        );
        let seed = json!({
            "at":now(),"projects":projects,"providers":NAMES,"notebooks":{},"workspaceControls":true,
            "agents":{"Claude":true,"Codex":true,"Antigravity":true,"Copilot":true},
            "accounts":{"defaults":{},"profiles":profiles}
        });
        fs::write(&page, html(&seed))?;
        let out = Command::new("node")
            .arg("tests/interface.cjs")
            .env("PAGE", &page)
            .output()?;
        ensure!(
            out.status.success(),
            "{} {}",
            utf8(&out.stdout),
            utf8(&out.stderr)
        );
    }
    Ok(())
}
