use crate::common::*;
pub struct Store {
    pub db: Connection,
    pub books: V,
}
fn row(db: &Connection, key: &str, section: &str, name: &str, value: &V) -> Result<()> {
    let raw = value.to_string();
    ensure!(raw.len() <= 8_000_000, "Record exceeds 8 MB.");
    db.execute("INSERT INTO notebook VALUES(?,?,?,?) ON CONFLICT(project,section,name) DO UPDATE SET body=excluded.body",[valid(key)?,section,valid(name)?,&raw])?;
    Ok(())
}
fn recover(chat: &mut V, ratings: &mut V) {
    let mut changed = false;
    if let Some(msgs) = chat.get_mut("messages").and_then(V::as_array_mut) {
        for m in msgs {
            if m["status"] == "pending" {
                changed = true;
                merge(
                    m,
                    json!({"status":"interrupted","text":"Session closed. Check provider history before retrying."}),
                );
            }
            if matches!(s(&m["quality"]), "accepted" | "rework")
                && m["route"].is_object()
                && m["status"] == "done"
            {
                let mut r = m["route"].clone();
                r["quality"] = m["quality"].clone();
                ratings[format!("{}-{}", s(&m["batch"]), s(&m["by"]))] = r;
            }
        }
    }
    if changed {
        merge(chat, json!({"unread":true,"unreadFailure":true}))
    }
}
impl Store {
    pub fn open(state: &Path) -> Result<Self> {
        private(state)?;
        let mut db = database(&state.join("workspace.sqlite3"))?;
        db.execute_batch("PRAGMA journal_mode=WAL;PRAGMA synchronous=FULL;
CREATE TABLE IF NOT EXISTS notebook(project TEXT,section TEXT,name TEXT,body TEXT NOT NULL,PRIMARY KEY(project,section,name));
CREATE TABLE IF NOT EXISTS launches(batch TEXT PRIMARY KEY,project TEXT,chat TEXT);")?;
        let tx = db.transaction()?;
        if tx.query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0))? == 0 {
            let path = state.join("workspace.json");
            if path.try_exists()? {
                let legacy: V = serde_json::from_slice(&fs::read(path)?)?;
                ensure!(legacy.is_object(), "Invalid legacy workspace.");
                for (k, b) in pairs(&legacy) {
                    valid(k)?;
                    ensure!(b.is_object(), "Invalid book.");
                    for (n, v) in pairs(b) {
                        if n != "sessions" {
                            row(&tx, k, "field", n, v)?
                        }
                    }
                    for c in list(&b["sessions"]) {
                        let mut c = c.clone();
                        let draft = c
                            .as_object_mut()
                            .context("Invalid chat")?
                            .remove("draft")
                            .unwrap_or(json!(""));
                        row(&tx, k, "chat", s(&c["id"]), &c)?;
                        row(&tx, k, "draft", s(&c["id"]), &draft)?;
                    }
                }
            }
            tx.execute_batch("PRAGMA user_version=1")?;
        }
        let mut books = json!({});
        let mut drafts = json!({});
        {
            let mut q = tx.prepare("SELECT * FROM notebook ORDER BY rowid")?;
            let mut rows = q.query([])?;
            while let Some(r) = rows.next()? {
                let k: String = r.get(0)?;
                let name: String = r.get(2)?;
                let data: V = serde_json::from_str(&r.get::<_, String>(3)?)?;
                match r.get::<_, String>(1)?.as_str() {
                    "field" => books[k][name] = data,
                    "chat" => {
                        let cs = &mut books[k]["sessions"];
                        if cs.is_null() {
                            *cs = json!([])
                        }
                        cs.as_array_mut().context("Invalid sessions")?.push(data)
                    }
                    "draft" => drafts[k][name] = data,
                    _ => {}
                }
            }
        }
        for (k, b) in books.as_object_mut().unwrap() {
            let mut ratings = b["ratings"].clone();
            let old = b["messages"].clone();
            recover(b, &mut ratings);
            if old != b["messages"] {
                for key in ["messages", "unread", "unreadFailure"] {
                    row(&tx, k, "field", key, &b[key])?
                }
            }
            if let Some(chats) = b.get_mut("sessions").and_then(V::as_array_mut) {
                for c in chats {
                    let id = valid(s(&c["id"]))?.to_owned();
                    let old = c.clone();
                    recover(c, &mut ratings);
                    if old != *c {
                        row(&tx, k, "chat", &id, c)?
                    }
                    c["draft"] = json!(s(&drafts[k][&id]));
                }
            }
            if ratings != b["ratings"] {
                row(&tx, k, "field", "ratings", &ratings)?;
                b["ratings"] = ratings;
            }
        }
        tx.commit()?;
        Ok(Self { db, books })
    }
    // Reject malformed renderer data before queuing, so it cannot block later saves.
    pub fn validate_patch(d: &V) -> Result<()> {
        ensure!(
            d.is_object() && d.get("removed").is_none_or(V::is_array),
            "Invalid notebook update."
        );
        for id in list(&d["removed"]) {
            valid(s(id))?;
        }
        for (section, field) in [("field", "fields"), ("chat", "chats"), ("draft", "drafts")] {
            ensure!(
                d.get(field).is_none_or(V::is_object),
                "Invalid notebook update."
            );
            for (n, v) in pairs(&d[field]) {
                valid(n)?;
                ensure!(v.to_string().len() <= 8_000_000, "Record exceeds 8 MB.");
                match section {
                    "field" if n == "sessions" => bail!("Invalid field."),
                    "chat" => ensure!(
                        v["id"] == *n && v.get("draft").is_none() && v["messages"].is_array(),
                        "Invalid chat."
                    ),
                    "draft" => ensure!(v.is_string(), "Invalid draft."),
                    _ => {}
                }
            }
        }
        Ok(())
    }
    pub fn patch(&mut self, k: &str, d: &V) -> Result<()> {
        valid(k)?;
        Self::validate_patch(d)?;
        let tx = self.db.transaction()?;
        for (section, field) in [("field", "fields"), ("chat", "chats"), ("draft", "drafts")] {
            for (n, v) in pairs(&d[field]) {
                row(&tx, k, section, n, v)?;
            }
        }
        for id in list(&d["removed"]) {
            tx.execute(
                "DELETE FROM notebook WHERE project=? AND section IN ('draft','chat') AND name=?",
                [k, valid(s(id))?],
            )?;
        }
        tx.commit()?;
        let b = &mut self.books[k];
        if b.is_null() {
            *b = json!({})
        }
        merge(b, d["fields"].clone());
        if d.get("chats").is_some() || d.get("drafts").is_some() || d.get("removed").is_some() {
            if b["sessions"].is_null() {
                b["sessions"] = json!([])
            }
            let cs = b["sessions"].as_array_mut().context("Invalid sessions")?;
            for (n, c) in pairs(&d["chats"]) {
                if let Some(old) = cs.iter_mut().find(|x| x["id"] == *n) {
                    let draft = old["draft"].take();
                    *old = c.clone();
                    old["draft"] = draft;
                } else {
                    let mut new = c.clone();
                    new["draft"] = json!("");
                    cs.push(new)
                }
            }
            cs.retain(|c| !list(&d["removed"]).contains(&c["id"]));
            for c in cs {
                if let Some(draft) = d["drafts"].get(s(&c["id"])) {
                    c["draft"] = draft.clone()
                }
            }
        }
        Ok(())
    }
    pub fn reserve(&self, k: &str, chat: &str, batch: &str) -> Result<()> {
        self.db
            .execute(
                "INSERT INTO launches VALUES(?,?,?)",
                [valid(batch)?, valid(k)?, valid(chat)?],
            )
            .context("This request was already approved.")?;
        Ok(())
    }
}
#[test]
fn upgrade_patch_recover() {
    let dir = tempfile::tempdir().unwrap();
    let open = || Store::open(dir.path()).unwrap();
    fs::write(
        dir.path().join("workspace.json"),
        r#"{"p":{"sessions":[{"id":"a","messages":[{"status":"pending"}],"draft":"x"}]}}"#,
    )
    .unwrap();
    let mut st = open();
    assert_eq!(
        st.books["p"]["sessions"][0]["messages"][0]["status"],
        "interrupted"
    );
    st.patch("p", &json!({"fields":{"note":"hi"},"drafts":{"a":"y"}}))
        .unwrap();
    assert!(st
        .patch("p", &json!({"fields":{"note":"lost"},"drafts":{"a":5}}))
        .is_err());
    st.reserve("p", "a", "batch").unwrap();
    drop(st);
    let st = open();
    assert_eq!(st.books["p"]["note"], "hi");
    assert_eq!(st.books["p"]["sessions"][0]["draft"], "y");
    assert!(st.reserve("p", "a", "batch").is_err());
}

#[test]
fn transactional_import() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("workspace.json");
    fs::write(
        &path,
        r#"{"good":{"title":"must roll back"},"z":{"sessions":[{"id":""}]}}"#,
    )?;
    assert!(Store::open(dir.path()).is_err());
    let db = database(&dir.path().join("workspace.sqlite3"))?;
    assert_eq!(
        db.query_row("SELECT count(*) FROM notebook", [], |r| r.get::<_, i64>(0))?,
        0
    );
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?,
        0
    );
    fs::write(&path, r#"{"good":{"title":"retry"}}"#)?;
    assert_eq!(Store::open(dir.path())?.books["good"]["title"], "retry");
    fs::write(&path, "{}")?;
    assert_eq!(Store::open(dir.path())?.books["good"]["title"], "retry");
    Ok(())
}
