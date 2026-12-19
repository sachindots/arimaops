use crate::{accounts::tool, common::*};
pub fn artifact(b: &V, q: &V) -> Result<(String, String)> {
    tool(s(&q["provider"]))?;
    ensure!(
        b["current"] == q["session"] && !s(&q["batch"]).is_empty(),
        "Return to the original conversation."
    );
    let mut matches = list(&b["sessions"])
        .iter()
        .filter(|c| c["id"] == q["session"])
        .flat_map(|c| list(&c["messages"]))
        .filter(|m| {
            m["status"] == "done"
                && m["by"] == q["provider"]
                && m["manual"] != true
                && m["batch"] == q["batch"]
        });
    let text = s(&matches.next().context("Select a completed response.")?["text"]);
    ensure!(
        matches.next().is_none() && text.len() <= 96000 && !text.contains('\0'),
        "Expected a single text artifact."
    );
    let pattern = regex::Regex::new(
        r"(?s)^```artifact ([A-Za-z0-9][A-Za-z0-9_.-]{0,79})\r?\n(.+?)\r?\n```$",
    )?;
    let m = pattern
        .captures(text.trim())
        .context("Expected a single text artifact.")?;
    ensure!(
        !m[1].contains("..")
            && !m[1].ends_with('.')
            && !m[2].trim().is_empty()
            && !m[2].lines().any(|x| x.trim_end() == "```"),
        "Invalid file name or multiple file blocks."
    );
    Ok((m[1].into(), m[2].into()))
}
pub fn export(path: &Path, text: &str) -> Result<()> {
    let parent = path.parent().context("Missing destination.")?;
    ensure!(
        parent.canonicalize()? == parent,
        "Choose a local folder without symbolic links."
    );
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(text.as_bytes())?;
    file.as_file().sync_all()?;
    file.persist_noclobber(path)
        .context("Choose a new name. Existing files are never replaced.")?;
    Ok(())
}
#[test]
fn trusted() -> Result<()> {
    let q = json!({"provider":"Claude","batch":"one","session":"a","text":"forged"});
    let mut b = json!({"current":"a","sessions":[{"id":"a","messages":[{"by":"Claude","batch":"one","status":"done","text":"```artifact x.txt\nhello\n```"}]}]});
    let (n, t) = artifact(&b, &q)?;
    assert_eq!(t, "hello");
    let dir = tempfile::tempdir()?;
    let p = dir.path().join(n);
    export(&p, &t)?;
    assert!(export(&p, "replace").is_err());
    assert_eq!(p.metadata()?.mode() & 0o777, 0o600);
    b["sessions"][0]["messages"][0]["manual"] = json!(true);
    assert!(artifact(&b, &q).is_err());
    Ok(())
}
