//! Disposable, stdio-only fixtures for the existing JS runners. No QA command in the shipped binary.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{collections::VecDeque, io::BufRead};

fn send(data: V) {
    println!("{data}");
}
fn phone(mode: &str) -> Result<()> {
    let password = token();
    let accept = mode != "changed";
    let record: crate::companion::Record =
        Arc::new(move |o, _| accept && o.request == "Keep the header?" && o.version == "one");
    let phone = Phone::start(0, &password, (mode != "status").then_some(record))?;
    let stamp = Instant::now() - Duration::from_secs(if mode == "stale" { 30 } else { 0 });
    phone.update(&[json!({"id":"repo","version":"one","name":"Atlas <API>","files":["private.py"],"total":3})],
        &json!({"repo":{"meta":{"request":"Keep the header?"},"notes":[{"text":"private memo"}],"sessions":[{"messages":[{"status":"pending","text":"private chat"}]}]}}),stamp);
    send(json!({"port":phone.port,"password":password}));
    std::io::stdin().read_line(&mut String::new())?;
    Ok(())
}
fn calls(p: PathBuf) -> Result<V> {
    let lines = fs::read_to_string(p).unwrap_or_default();
    Ok(V::Array(
        lines
            .lines()
            .map(serde_json::from_str)
            .collect::<Result<_, _>>()?,
    ))
}
#[derive(Default)]
struct Confirmations {
    choices: VecDeque<V>,
    dialogs: Vec<V>,
    sent: std::collections::BTreeSet<String>,
    allowed: Option<(String, String)>,
}
impl Client {
    fn sync(&self, f: impl FnOnce(&mut Desk) -> Result<V> + Send + 'static) -> Result<V> {
        let (tx, rx) = mpsc::channel();
        self.queue(move |d| {
            let _ = tx.send(d.flush().and_then(|_| f(d)));
        });
        rx.recv_timeout(Duration::from_secs(35))?
    }
}
fn fake_tools(folder: &Path) -> Result<()> {
    fs::create_dir(folder)?;
    std::os::unix::fs::symlink(which("git").context("Missing Git")?, folder.join("git"))?;
    std::os::unix::fs::symlink(which("diff").context("Missing diff")?, folder.join("diff"))?;
    let wrapper = folder.join("bwrap");
    fs::write(&wrapper, include_str!("copilot_bwrap.sh"))?;
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o700))?;
    for n in NAMES {
        let p = folder.join(tool(n)?);
        fs::write(
            &p,
            if n == "Copilot" {
                include_str!("../fake_copilot.py")
            } else {
                include_str!("fixture_cli.cjs")
            },
        )?;
        fs::set_permissions(&p, fs::Permissions::from_mode(0o700))?;
    }
    env::set_var("HOME", folder.parent().unwrap());
    env::set_var("PATH", folder);
    Ok(())
}
#[test]
#[ignore = "interactive stdio fixture for the JS tests"]
fn serve() -> Result<()> {
    let mode = env::var("ARIMA_FIXTURE")?;
    let option = env::var("ARIMA_FIXTURE_OPTION")?;
    if mode == "phone" {
        return phone(&option);
    }
    let agents = mode == "agents";
    ensure!(agents || mode == "integration", "Unexpected host");
    let live = agents && matches!(option.as_str(), "--live" | "--preflight");
    let dir = tempfile::tempdir()?;
    let base = dir.path();
    let bin = base.join(if agents { "bin" } else { "tools" });
    env::set_var("GIT_CONFIG_GLOBAL", "/dev/null");
    env::set_var("GIT_CONFIG_NOSYSTEM", "1");
    if live {
        crate::workspace::desktop_path()
    } else {
        fake_tools(&bin)?;
    }
    let briefs: V = serde_json::from_str(include_str!("briefs.json"))?;
    let root = base.join("Example");
    let file = root.join("config.json");
    let mut roots = vec![];
    if !agents {
        fs::create_dir(&root)?;
        crate::workspace::initialize(&root, false)?;
        fs::write(&file, "{\"rate\":0}\n")?;
        fs::write(root.join(".env"), "synthetic private value")?;
        roots.push(root)
    }
    let confirm = Arc::new(Mutex::new(Confirmations::default()));
    let approve = confirm.clone();
    let host: Host = Arc::new(move |req| {
        let Native::Dialog(q) = req else {
            return Ok(V::Null);
        };
        let mut log = approve.lock().unwrap();
        log.dialogs.push(json!([q["title"], q["detail"]]));
        let ok = if agents {
            log.allowed.take().is_some_and(|(n, prompt)| {
                q["title"] == "Send this exact prompt?"
                    && q["button"] == format!("Send to {n}")
                    && s(&q["detail"]).ends_with(&format!("\n\n{prompt}"))
                    && log.sent.insert(n)
            })
        } else if log
            .choices
            .front()
            .is_some_and(|choice| choice[0] == q["title"])
        {
            log.choices.pop_front().unwrap()[1] == true
        } else {
            false
        };
        Ok(json!({"ok":ok}))
    });
    let client = start(
        base,
        &roots,
        Arc::new(|event| send(json!({"event":event}))),
        host,
        false,
        "",
    )?;
    client.sync(move |d| {
        if !live {
            d.enable_test_providers();
        }
        for name in NAMES {
            d.a.status[name]["system"] = if live && name == "Copilot" {
                json!({"state":"missing"})
            } else if live {
                inspect(name, &env::vars().collect(), false)
            } else {
                json!({"state":"signedIn"})
            };
        }
        if !agents {
            d.store.patch(
                &d.projects.items[0].0,
                &json!({"fields":{"notes":[{"id":"private","text":"Synthetic private note"}]}}),
            )?;
        }
        Ok(V::Null)
    })?;
    let password = token();
    for line in std::io::stdin().lock().lines() {
        let msg: V = serde_json::from_str(&line?)?;
        let op = s(&msg["op"]);
        if op == "quit" {
            break;
        }
        if let Some(packet) = msg.get("packet") {
            let mut q = packet.clone();
            if agents {
                match s(&q["type"]) {
                    "create-project" => q["folder"] = json!(base),
                    "patch" | "focus" | "stop" => {}
                    "ready" | "hide-terminal" => continue,
                    "review" => {
                        let n = s(&q["to"][0]);
                        ensure!(
                            option != "--preflight"
                                && !(live && n == "Copilot")
                                && NAMES.contains(&n)
                                && q["to"] == json!([n])
                                && q["body"] == briefs[n]
                                && q["route"].is_null()
                                && q["accounts"] == json!({n:"system"}),
                            "Unexpected outgoing request"
                        );
                        confirm.lock().unwrap().allowed =
                            Some((n.into(), s(&briefs[n]).to_string()));
                    }
                    _ => bail!("Unsupported action"),
                }
            } else if q["type"] == "ready" {
                continue;
            }
            client.packet(q);
            continue;
        }
        let value = match op {
            "confirm" => {
                confirm
                    .lock()
                    .unwrap()
                    .choices
                    .push_back(msg["choice"].clone());
                json!(true)
            }
            "outside-edit" => {
                fs::write(&file, "{\"rate\":7}\n")?;
                json!(true)
            }
            "phone" => {
                let pw = password.clone();
                client.sync(move|d|{
                    if d.phone.is_none(){
                        let peer=d.client.clone();
                        let record:crate::companion::Record=Arc::new(move|o,choice|
                            peer.sync(move|d|Ok(json!(d.record(o,&choice)?))).is_ok_and(|v|v==true));
                        d.phone=Some(Phone::start(0,&pw,Some(record))?);
                    }
                    d.scan();
                    Ok(json!({"auth":format!("Basic {}",STANDARD.encode(format!("dot:{pw}"))),"port":d.phone.as_ref().unwrap().port}))
                })?
            }
            "page" | "inspect" | "reopen" => {
                let reopen = op == "reopen" || op == "page" && !agents;
                let folders = roots.clone();
                let seed = client.sync(move |d| {
                    if reopen {
                        ensure!(d.reviews.is_empty(), "Pending reviews");
                        d.store = Store::open(&d.state)?;
                        d.projects = Projects::new(&d.store.db, &folders)?;
                    }
                    d.seed()
                })?;
                let log = confirm.lock().unwrap();
                if agents {
                    if op == "page" {
                        json!({"html":html(&seed),"briefs":briefs,"profiles":seed["accounts"]["profiles"],"restricted":seed["accounts"]["networkBlocked"]})
                    } else {
                        let mut repos = json!({});
                        let mut history = json!({});
                        for p in list(&seed["projects"]) {
                            repos[s(&p["id"])] = p["name"].clone();
                        }
                        if !live {
                            for n in NAMES {
                                history[n] = calls(bin.join(format!("{}.txt", tool(n)?)))?;
                            }
                        }
                        json!({"repos":repos,"books":seed["notebooks"],"requests":log.sent,"calls":history})
                    }
                } else if op == "page" {
                    json!(html(&seed))
                } else {
                    json!({"dialogs":log.dialogs,"remaining":log.choices,"content":fs::read_to_string(&file)?,
                           "book":seed["notebooks"][s(&seed["projects"][0]["id"])],"calls":calls(bin.join("calls"))?})
                }
            }
            _ => bail!("Invalid fixture command"),
        };
        send(json!({"seq":msg["seq"],"value":value}));
    }
    client.close();
    Ok(())
}
