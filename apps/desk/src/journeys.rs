//! Exercise the shared bridge in a child with only disposable local CLIs.
use crate::{bridge, common::*, workspace::*};
use std::sync::mpsc;
fn install(bin: &Path, name: &str, text: &str) -> Result<()> {
    let p = bin.join(name);
    fs::write(&p, text)?;
    fs::set_permissions(p, fs::Permissions::from_mode(0o700))?;
    Ok(())
}
#[test]
fn provider_journey() -> Result<()> {
    if env::var_os("ARIMA_DISPOSABLE_TEST").is_none() {
        let t = tempfile::tempdir()?;
        let bin = t.path().join("bin");
        fs::create_dir(&bin)?;
        for name in ["claude", "agy", "codex", "gh"] {
            install(&bin, name, include_str!("test_cli.sh"))?
        }
        install(&bin, "copilot", include_str!("../tests/fake_copilot.py"))?;
        install(
            &bin,
            "copilot-wrapper",
            include_str!("../tests/support/copilot_bwrap.sh"),
        )?;
        install(
            &bin,
            "bwrap",
            r#"#!/bin/bash
if [[ $1 == --die-with-parent ]]; then exec "${0%/*}/copilot-wrapper" "$@"; fi
if [[ $1 == --help ]]; then exit 0;fi
[[ $* == *"--unshare-net"* && $* == *"--unshare-pid"* ]] || exit 2
if [[ $* == *bad ]];then echo "check failed";exit 1;fi
echo "check passed"
"#,
        )?;
        install(
            &bin,
            "arecord",
            r#"#!/bin/bash
[[ $* == *"-d 6"* && $* == *"-r 16000"* && $* == *"-c 1"* ]] || exit 1
printf fixture > "${!#}"
"#,
        )?;
        install(
            &bin,
            "whisper-cli",
            r#"#!/bin/bash
[[ -s ${!#} ]] && echo "Local transcript"
"#,
        )?;
        for (stage, expected) in [("full", 0), ("interrupt", 86), ("restart", 0)] {
            let result = Command::new(env::current_exe()?)
                .env_clear()
                .env("ARIMA_WHISPER_MODEL", bin.join("whisper-cli"))
                .env("HOME", t.path())
                .env("TMPDIR", t.path())
                .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
                .env("ARIMA_DISPOSABLE_TEST", stage)
                .args(["--exact", "journeys::provider_journey", "--nocapture"])
                .output()?;
            ensure!(
                result.status.code() == Some(expected),
                "{stage} {} {}",
                utf8(&result.stdout),
                utf8(&result.stderr)
            );
        }
        return Ok(());
    }
    let state = home().join("state");
    let root = home().join("Project");
    let copilot = crate::accounts::which("copilot").context("Missing stand-in")?;
    ensure!(
        copilot == home().join("bin/copilot")
            && fs::read_to_string(copilot)? == include_str!("../tests/fake_copilot.py"),
        "This journey requires the disposable Copilot CLI."
    );
    let stage = env::var("ARIMA_DISPOSABLE_TEST")?;
    if stage == "full" {
        fs::create_dir(&root)?;
        initialize(&root, true)?;
        fs::write(root.join("working"), "local edits")?;
        fs::write(root.join(".env"), "secret")?;
    }
    let (tx, rx) = mpsc::channel();
    let accept = Stop::default();
    let approved = accept.clone();
    let client = bridge::start(
        &state,
        std::slice::from_ref(&root),
        Arc::new(move |event| {
            let _ = tx.send(event);
        }),
        Arc::new(move |req| {
            if let bridge::Native::Dialog(_) = req {
                return Ok(json!({"ok":approved.load(Ordering::Relaxed)}));
            }
            Ok(V::Null)
        }),
        false,
        "",
    )?;
    client.queue(|d| d.enable_test_providers());
    let key = id(&root);
    let send = |op: &str, mut q: V| {
        q["id"] = json!(key);
        q["type"] = json!(op);
        client.packet(q)
    };
    let event = |kind: &str| {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            let v = rx
                .recv_timeout(until.saturating_duration_since(Instant::now()))
                .expect("missing event");
            if v["type"] == kind {
                break v;
            }
            assert_ne!(v["type"], "error", "{v}");
        }
    };
    let wait = |status: &str| loop {
        let e = event("run");
        let r = &e["run"];
        assert!(!r.to_string().contains("private-session"));
        assert!(!r.to_string().contains("bf98d735"));
        assert!(!r.to_string().contains("PRIVATE"));
        if r["state"] == status {
            break r.clone();
        }
        assert_ne!(r["state"], "failed", "{r}");
    };
    let start = |provider: &str, text: &str| {
        let mut q = json!({"request":token(),"text":text,"provider":provider});
        if provider == "Copilot" && text == "write" {
            merge(&mut q, json!({"model":"sample-2","effort":"high"}));
        }
        match provider {
            "Claude" => q["tier"] = json!("quick"),
            "Codex" => q["tier"] = json!("deep"),
            _ => {}
        }
        send("run-start", q);
        wait("working")
    };
    send("dictate", json!({"start":true}));
    assert_eq!(event("voice")["state"], "listening");
    assert_eq!(event("voice")["state"], "processing");
    assert_eq!(event("voice")["text"], "Local transcript");
    send("ready", V::Null);
    send("focus", V::Null);
    loop {
        let e = event("accounts");
        if list(&e["data"]["profiles"])
            .iter()
            .all(|x| x["state"] == "signedIn")
        {
            break;
        }
    }
    if stage == "interrupt" {
        let r = start("Copilot", "wait for a crash");
        loop {
            let e = event("run");
            if e["run"]["id"] == r["id"] && e["run"]["steps"][0]["text"] == "Read README.md" {
                // Exit the disposable host mid-turn without calling close or
                // stopping the worker. Reopen this same database in a new host.
                std::process::exit(86);
            }
        }
    }
    if stage == "restart" {
        let seed = client.seed()?;
        let prior = list(&seed["runs"])
            .iter()
            .find(|r| r["goal"] == "wait for a crash")
            .unwrap();
        assert_eq!(prior["state"], "interrupted");
        assert!(prior.get("_session").is_none());
        send(
            "run-reply",
            json!({"run":prior["id"],"text":"change after restart"}),
        );
        let r = wait("review");
        assert_eq!(r["id"], prior["id"]);
        assert_eq!(r["files"][0]["path"], "plan.txt");
        assert!(!root.join("plan.txt").exists());
        send("run-discard", json!({"run":r["id"],"rev":r["rev"]}));
        event("run-gone");
        assert!(!state.join("work").join(s(&r["id"])).exists());
        client.close();
        return Ok(());
    }
    for provider in ["Claude", "Copilot"] {
        send(
            "run-start",
            json!({"request":"bad","provider":provider,"text":"no"}),
        );
        assert!(s(&event("error")["message"]).contains("Allow agents"));
    }
    send("allow-agents", V::Null);
    event("agents-allowed");
    for provider in crate::accounts::NAMES {
        let first = start(provider, "write");
        let rid = &first["id"];
        // Auto takes the tier's model; a manual model records no tier; no tier means Standard.
        let (tier, model, usage) = match provider {
            "Claude" => (
                json!("quick"),
                "haiku",
                json!({"input":10,"cached":20,"output":3,"cost":0.5}),
            ),
            "Codex" => (
                json!("deep"),
                "gpt-6.3-astra",
                json!({"input":100,"cached":60,"output":7}),
            ),
            "Copilot" => (V::Null, "sample-2", V::Null),
            _ => (json!("standard"), "", V::Null),
        };
        assert_eq!(first["tier"], tier);
        assert_eq!(first["model"], model);
        assert_eq!(first["features"]["verb"], "write");
        let mut r = wait("review");
        assert_eq!(r["turns"][0]["usage"], usage);
        assert_eq!(
            r["effort"],
            if matches!(provider, "Codex" | "Copilot") {
                "high"
            } else {
                ""
            }
        );
        assert_eq!(r["files"][0]["path"], "greeting.txt");
        assert!(!root.join("greeting.txt").exists());
        if matches!(provider, "Claude" | "Copilot") {
            assert_eq!(r["leftOut"], json!([".env"]));
            send("patch", json!({"data":{"fields":{"check":"bad"}}}));
            send("run-check", json!({"run":rid}));
            let failed = wait("review");
            assert_eq!(failed["check"]["ok"], false);
            send(
                "run-apply",
                json!({"run":rid,"tree":r["tree"],"rev":r["rev"]}),
            );
            assert!(s(&event("error")["message"]).contains("changed"));
            send("patch", json!({"data":{"fields":{"check":"good"}}}));
            send("run-reply", json!({"run":rid,"text":"Fix the check"}));
            r = wait("review");
            assert_eq!(r["check"]["ok"], true);
            if provider == "Copilot" {
                assert_eq!(r["model"], "sample-2");
                assert_eq!(r["effort"], "high");
                assert_eq!(r["turns"][1]["reply"], "Received the failing output.");
                assert_eq!(r["turns"][1]["actualModel"], "sample-2");
                assert_eq!(r["steps"][0]["text"], "Edited greeting.txt");
                assert_eq!(r["steps"][0]["ok"], true);
            }
            send("patch", json!({"data":{"fields":{"check":""}}}));
        }
        send("run-diff", json!({"run":rid}));
        assert!(s(&event("run-diff")["diff"]).contains("+hello"));
        send(
            "run-apply",
            json!({"run":rid,"tree":r["tree"],"rev":r["rev"]}),
        );
        let applied = wait("applied");
        assert_eq!(
            fs::read_to_string(root.join("greeting.txt"))?,
            if provider == "Copilot" {
                "hello world\n"
            } else {
                "hello\n"
            }
        );
        assert_eq!(fs::read_to_string(root.join(".env"))?, "secret");
        send("run-undo", json!({"run":rid,"rev":applied["rev"]}));
        wait("review");
        assert!(!root.join("greeting.txt").exists());
        send("run-reply", json!({"run":rid,"text":"more"}));
        let done = wait("review");
        send("run-discard", json!({"run":rid,"rev":done["rev"]}));
        event("run-gone");
        assert_eq!(git(&root, &["for-each-ref", "refs/arimaops"])?, "");
    }
    for provider in ["Claude", "Copilot"] {
        let r = start(provider, "wait");
        if provider == "Copilot" {
            loop {
                let step = event("run");
                if step["run"]["steps"][0]["text"] == "Read README.md" {
                    break;
                }
            }
        }
        send("run-reply", json!({"run":r["id"],"text":"change"}));
        let result = wait("review");
        assert_eq!(result["turns"][0]["outcome"], "stopped");
        if provider == "Copilot" {
            assert_eq!(result["files"][0]["path"], "plan.txt");
            assert!(!root.join("plan.txt").exists());
        }
        let mut ids = vec![];
        for i in 0..4 {
            send(
                "run-start",
                json!({"provider":provider,"text":"wait","request":format!("{provider}{i}")}),
            );
            loop {
                let e = event("run");
                if e["request"] == format!("{provider}{i}") {
                    ids.push(e["run"]["id"].clone());
                    break;
                }
            }
        }
        send(
            "run-start",
            json!({"provider":provider,"text":"wait","request":format!("{provider}fifth")}),
        );
        let fifth = loop {
            let e = event("run");
            if e["request"] == format!("{provider}fifth") {
                break e["run"].clone();
            }
        };
        assert_eq!(fifth["state"], "queued");
        for id in &ids {
            send("run-stop", json!({"run":id,"turn":1}))
        }
        // A job ending starts the queued run by itself.
        let (mut stopped, mut live) = (0, false);
        while stopped < 4 || !live {
            let r = event("run")["run"].clone();
            stopped += (r["state"] == "stopped") as i32;
            live |= r["id"] == fifth["id"] && r["state"] == "working";
        }
        send("run-stop", json!({"run":fifth["id"],"turn":1}));
        wait("stopped");
    }
    // A plan run whose check keeps failing: a fix turn, then one turn a tier up in a fresh session, then it stops.
    send("patch", json!({"data":{"fields":{"check":"bad"}}}));
    send(
        "run-start",
        json!({"provider":"Claude","text":"write","request":"plan","tier":"quick","plan":"pl1"}),
    );
    let mut turns = 0;
    let ladder = loop {
        let r = event("run")["run"].clone();
        turns = turns.max(list(&r["turns"]).len());
        if r["state"] == "review" && turns == 3 && r["check"]["ok"] == false {
            break r;
        }
    };
    assert_eq!(
        (ladder["attempt"].clone(), ladder["tier"].clone()),
        (json!(2), json!("standard"))
    );
    assert_eq!(ladder["turns"][1]["text"], "Fix the check");
    assert_eq!(ladder["model"], "");
    send(
        "run-discard",
        json!({"run":ladder["id"],"rev":ladder["rev"]}),
    );
    event("run-gone");
    send("patch", json!({"data":{"fields":{"check":""}}}));
    for (text, reason) in [
        ("limit", "Usage limit"),
        ("auth", "Login required"),
        ("startup", "Login required"),
    ] {
        let r = start("Copilot", text);
        let failed = wait("failed");
        assert_eq!(failed["id"], r["id"]);
        assert!(s(&failed["error"]).starts_with(reason), "{failed}");
        assert!(!state.join("work").join(s(&r["id"])).exists());
    }
    let names = json!(crate::accounts::NAMES);
    let msg = "Only this evidence";
    send(
        "patch",
        json!({"data":{"fields":{"current":"chat","notes":"private note"},"chats":{"chat":{"id":"chat","title":"One","messages":[],"to":names}},"drafts":{"chat":msg}}}),
    );
    let q = json!({"to":names,"batch":"batch","session":"chat","body":msg});
    send("review", q.clone());
    event("dismiss");
    assert_eq!(
        client.seed()?["notebooks"][&key]["sessions"][0]["draft"],
        msg
    );
    accept.store(true, Ordering::Relaxed);
    send("review", q);
    event("sent");
    for _ in crate::accounts::NAMES {
        let answer = event("answer");
        assert_eq!(answer["status"], "done", "{answer}");
        assert!(!answer.to_string().contains("private note"));
    }
    for mask in 0..8 {
        let recipients: Vec<_> = crate::accounts::NAMES
            .into_iter()
            .enumerate()
            .filter_map(|(i, n)| (n == "Copilot" || (mask & (1 << i)) != 0).then_some(n))
            .collect();
        let batch = format!("combo{mask}");
        let text = if mask == 0 {
            "wait for stop"
        } else {
            "Compare this"
        };
        send(
            "patch",
            json!({"data":{"chats":{"chat":{"id":"chat","messages":[],"to":recipients}},"drafts":{"chat":text}}}),
        );
        send(
            "review",
            json!({"to":recipients,"batch":batch,"session":"chat","body":text}),
        );
        assert_eq!(event("sent")["to"], json!(recipients));
        if mask == 0 {
            send(
                "stop",
                json!({"session":"chat","batch":batch,"provider":"Copilot"}),
            );
        }
        let mut outstanding = recipients.into_iter().collect::<HashSet<_>>();
        while !outstanding.is_empty() {
            let a = event("answer");
            assert!(outstanding.remove(s(&a["provider"])));
            assert_eq!(
                a["status"],
                if mask == 0 { "cancelled" } else { "done" },
                "{a}"
            );
            assert!(!a.to_string().contains("PRIVATE"));
        }
    }
    let content = "{\"rate\":0}\n";
    let base = hash(content);
    fs::write(root.join("config.json"), content)?;
    send(
        "patch",
        json!({"data":{"chats":{"chat":{"id":"chat","task":{"base":base,"path":"config.json","rule":{"kind":"json","pointer":"/rate","expected":"3"}},"messages":[{"batch":"repair","by":"Claude","status":"done","text":"{\"rate\":3}"}]}}}}),
    );
    send(
        "check-edit",
        json!({"base":base,"session":"chat","path":"config.json","batch":"repair","text":"forged"}),
    );
    let edit = event("checked-edit");
    assert!(edit["error"].is_null(), "{edit}");
    assert_eq!(
        fs::read_to_string(root.join("config.json"))?,
        "{\"rate\":3}\n"
    );
    for (n, used) in [("Codex", 40.0), ("Antigravity", 50.0)] {
        let e: Env = env::vars().collect();
        let v = crate::accounts::inspect(n, &e, true);
        assert_eq!(v["limits"][0]["used"], used);
        assert_eq!(
            crate::accounts::models(n, Some(&e))
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }
    assert_eq!(crate::accounts::copilot()["unlimited"], json!(["Chat"]));
    for (text, reason) in [("limit", "Usage limit"), ("flood", "Output limit")] {
        let request = crate::review::Request {
            provider: "Claude".into(),
            env: env::vars().collect(),
            model: String::new(),
            effort: String::new(),
        };
        let e = request
            .run(text, &Stop::default(), |_| panic!("private output"))
            .unwrap_err()
            .to_string();
        assert!(e.contains(reason) && !e.contains("PRIVATE"), "{e}");
    }
    let env: Env = env::vars().collect();
    assert_eq!(
        crate::accounts::models("Copilot", Some(&env))[2]["id"],
        "sample-2"
    );
    let status = crate::accounts::inspect("Copilot", &env, true);
    assert_eq!(status["limits"][0]["used"], 40.0);
    assert_eq!(status["unlimited"], json!(["Completions"]));
    for (text, reason) in [
        ("limit", "Usage limit"),
        ("auth", "Login required"),
        ("startup", "Login required"),
        ("flood", "Output limit"),
    ] {
        let request = crate::review::Request {
            provider: "Copilot".into(),
            env: env.clone(),
            model: "sample-2".into(),
            effort: "high".into(),
        };
        let e = request
            .run(text, &Stop::default(), |_| panic!("private output"))
            .unwrap_err()
            .to_string();
        assert!(e.contains(reason) && !e.contains("PRIVATE"), "{e}");
    }
    let pending = start("Claude", "wait until close");
    loop {
        let e = event("run");
        if e["run"]["id"] == pending["id"] && !list(&e["run"]["steps"]).is_empty() {
            break;
        }
    }
    client.close();
    let db = database(&state.join("workspace.sqlite3"))?;
    let row: String = db.query_row(
        "SELECT body FROM runs WHERE id=?",
        [s(&pending["id"])],
        |r| r.get(0),
    )?;
    assert_eq!(serde_json::from_str::<V>(&row)?["state"], "stopped");
    // The fake CLI owns only the disposable home. No model call is necessary
    // to distinguish a signed-out CLI from a signed-in gh quota source.
    assert_eq!(crate::copilot::rpc(&env, "account.logoutCurrent")?, true);
    assert_eq!(
        crate::accounts::inspect("Copilot", &env, false)["state"],
        "signedOut"
    );
    assert_eq!(crate::accounts::copilot()["unlimited"], json!(["Chat"]));
    fs::remove_file(home().join("copilot-signed-out"))?;
    Ok(())
}
