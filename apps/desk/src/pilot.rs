use crate::{
    accounts::installed, checks, common::*, editor, review::Request, trial::*, workspace::*,
};
fn confirm(action: &str, detail: &str) -> Result<()> {
    println!("{detail}\nType {action} to continue, or Enter to stop.");
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    ensure!(line.trim() == action, "Cancelled.");
    Ok(())
}
fn send(n: &str, text: &str) -> Result<String> {
    confirm(
        "send",
        &format!("{n} · One request using subscription quota.\n\n{text}"),
    )?;
    Request {
        provider: n.into(),
        env: env::vars().collect(),
        model: String::new(),
        effort: String::new(),
    }
    .run(text, &Stop::default(), |_| {})
}
pub fn run(live: bool) -> Result<()> {
    ensure!(
        !live || installed("Claude") && installed("Codex"),
        "Missing CLI. No request sent."
    );
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    initialize(root, false)?;
    let file = root.join("export.py");
    fs::write(&file, ORIGINAL)?;
    git(root, &["add", "--", "export.py"])?;
    let mut trial = Trial::default();
    let answer = if live {
        Some(send("Claude", &brief())?)
    } else {
        None
    };
    let proof = trial.run(answer.as_deref())?;
    let text = trial.candidate.clone();
    let base = s(&proof["base"]);
    let diff = editor::proposal(root, "export.py", base, &text)?;
    ensure!(diff == proof["diff"], "Proposal changed.");
    println!(
        "Reproduced · {}\nChecks passed · {}",
        proof["before"], proof["checks"]
    );
    if live {
        let raw=send("Codex",&format!("Review this synthetic CSV repair independently. Check streaming, quoting and exactly one id,name header for empty input and reusable lists. Reject additional side effects. Return only JSON with verdict (approve or block) and reason.\nOriginal file\n{ORIGINAL}\nProposed file\n{text}"))?;
        let v = checks::strict(&raw)?;
        ensure!(
            pairs(&v).count() == 2
                && (1..=500).contains(&s(&v["reason"]).trim().len())
                && v["verdict"] == "approve",
            "The reviewer blocked this change or returned an invalid review."
        );
        println!("Codex · {}", v["reason"])
    }
    confirm(
        "apply",
        &format!(
            "Only the temporary repository will change.\nSHA-256 · {}\n{diff}",
            hash(&text)
        ),
    )?;
    trial.accept(s(&proof["ticket"]))?;
    editor::save(root, "export.py", base, &text)?;
    git(root, &["diff", "--check"])?;
    ensure!(
        git(root, &["diff", "--name-only"])? == "export.py" && fs::read_to_string(file)? == text,
        "Saved file differs."
    );
    Trial::default().run(answer.as_deref())?;
    println!("Saved bytes and all three checks verified.");
    Ok(())
}
