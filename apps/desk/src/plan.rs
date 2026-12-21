//! The planner's reply, checked before any worker starts. The reply is untrusted data.
use crate::{accounts::NAMES, common::*, review::Tier};
use regex::Regex;
use serde::{Deserialize, Serialize};

const SKILL: &str = include_str!("../playbooks/arima-plan/SKILL.md");

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
pub struct Card {
    pub id: u8,
    pub title: String,
    pub brief: String,
    pub owns: Vec<String>,
    #[serde(default)]
    pub reads: Vec<String>,
    pub acceptance: String,
    #[serde(default)]
    pub after: Vec<u8>,
    pub tier: Tier,
    pub agent: String,
}
/// One design direction for work people look at. The person keeps one before the plan runs.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
pub struct Look {
    pub name: String,
    pub brief: String,
}
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
pub struct Plan {
    #[serde(default)]
    pub goal: String,
    /// Plain text, or an A2UI ChoicePicker kept as its bare basic-catalog component.
    #[serde(default)]
    pub questions: Vec<V>,
    #[serde(default)]
    pub assumptions: Vec<String>,
    #[serde(default)]
    pub decisions: Vec<String>,
    #[serde(default)]
    pub check: String,
    #[serde(default)]
    pub looks: Vec<Look>,
    #[serde(default)]
    pub cards: Vec<Card>,
}

/// The planner's instructions, the project check it should keep or propose, and the request.
pub fn prompt(request: &str, check: &str) -> String {
    let body = SKILL.split("\n---\n").nth(1).unwrap_or(SKILL).trim();
    let check = if check.is_empty() {
        "The project has no check yet. Propose one.".into()
    } else {
        format!("The project check is `{check}`. Keep it unless it cannot test this request.")
    };
    format!("{body}\n\n{check}\n\nRequest:\n{request}")
}

/// One JSON object from the reply: the first fenced block that parses, else the outermost braces.
fn extract(reply: &str) -> Option<V> {
    let whole = reply
        .find('{')
        .zip(reply.rfind('}'))
        .and_then(|(a, b)| reply.get(a..=b));
    reply
        .split("```")
        .skip(1)
        .step_by(2)
        .map(|b| b.strip_prefix("json").unwrap_or(b))
        .chain(whole)
        .find_map(|t| {
            serde_json::from_str::<V>(t.trim())
                .ok()
                .filter(V::is_object)
        })
}

fn text(t: &str, max: usize, what: &str) -> Result<()> {
    ensure!(
        t.chars().count() <= max && !t.contains('\0'),
        "{what} is too long (up to {max} characters)."
    );
    Ok(())
}
fn items(v: &[String], count: usize, max: usize, what: &str) -> Result<()> {
    ensure!(v.len() <= count, "Use up to {count} {what}.");
    v.iter().try_for_each(|t| text(t, max, what))
}
fn norm(p: &str) -> &str {
    p.trim_start_matches("./").trim_end_matches('/')
}
fn glob(p: &str) -> bool {
    p.contains(['*', '?', '['])
}
fn stem(p: &str) -> &str {
    &p[..p.find(['*', '?', '[']).unwrap_or(p.len())]
}
/// Whether two owned paths can name the same file. Globs compare by their literal start, so
/// `src/*.css` and `src/app.js` count as shared: a false alarm is cheaper than an overwrite.
pub fn overlap(a: &str, b: &str) -> bool {
    let (a, b) = (norm(a), norm(b));
    if glob(a) || glob(b) {
        let (x, y) = (stem(a), stem(b));
        x.starts_with(y) || y.starts_with(x)
    } else {
        a == b || a.starts_with(&format!("{b}/")) || b.starts_with(&format!("{a}/"))
    }
}
/// Whether a changed file is covered by an owned path, folder or glob.
pub fn inside(file: &str, pattern: &str) -> bool {
    let p = norm(pattern);
    if !glob(p) {
        return file == p || file.starts_with(&format!("{p}/"));
    }
    let re = regex::escape(p)
        .replace(r"\*\*/", "(.*/)?")
        .replace(r"\*\*", ".*")
        .replace(r"\*", "[^/]*")
        .replace(r"\?", "[^/]");
    Regex::new(&format!("^{re}$")).is_ok_and(|r| r.is_match(file))
}
/// Files a plan run changed outside its card's paths, plus the project check script unless the
/// card names that exact file. Renamed files count from both ends.
pub fn outside(r: &V, check: &str) -> Vec<String> {
    let owns: Vec<&str> = list(&r["owns"]).iter().map(s).collect();
    let words: Vec<&str> = check
        .split(|c: char| c.is_whitespace() || "'\";&|()<>=".contains(c))
        .map(|w| w.trim_start_matches("./"))
        .collect();
    let mut changed: Vec<&str> = list(&r["files"]).iter().map(|f| s(&f["path"])).collect();
    changed.extend(list(&r["_renames"]).iter().map(|x| s(&x[0][0])));
    let mut out: Vec<String> = changed
        .into_iter()
        .filter(|f| {
            !owns.iter().any(|p| inside(f, p))
                || words.contains(f) && !owns.iter().any(|p| norm(p) == *f)
        })
        .map(String::from)
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Check every rule before a worker starts. `agents` are the ones that can run now, best first;
/// a card naming a known agent that is not among them moves to the first one.
pub fn parse(reply: &str, agents: &[&str]) -> Result<Plan> {
    ensure!(reply.len() <= 200_000, "The plan is too long.");
    let mut v = extract(reply).context("No plan found in the reply.")?;
    for c in v["cards"].as_array_mut().into_iter().flatten() {
        if let Some(t) = c["tier"].as_str() {
            c["tier"] = json!(t.to_lowercase())
        }
    }
    let mut plan: Plan = serde_json::from_value(v).context("The plan has the wrong shape.")?;
    text(&plan.goal, 500, "The goal")?;
    text(&plan.check, 1000, "The check")?;
    ensure!(plan.questions.len() <= 3, "Use up to 3 questions.");
    plan.questions.iter_mut().try_for_each(question)?;
    items(&plan.assumptions, 10, 600, "assumptions")?;
    // Room for the person's answers to inline questions, which join the decisions.
    items(&plan.decisions, 15, 600, "decisions")?;
    // Decisions go into every worker prompt, which must stay under 16,000 characters.
    text(&plan.decisions.concat(), 6000, "All decisions together")?;
    ensure!(plan.looks.len() <= 3, "Offer up to 3 looks.");
    for l in &plan.looks {
        ensure!(
            !l.name.trim().is_empty() && !l.brief.trim().is_empty(),
            "Each look needs a name and a brief."
        );
        text(&l.name, 40, "A look name")?;
        text(&l.brief, 800, "A look brief")?;
    }
    ensure!(
        plan.cards.len() <= 5 && (!plan.cards.is_empty() || !plan.questions.is_empty()),
        "Use one to five tasks."
    );
    let mut seen: Vec<u8> = vec![];
    for c in plan.cards.iter_mut() {
        let n = c.id;
        ensure!((1..=5).contains(&n), "Number tasks 1 to 5.");
        ensure!(
            !c.title.trim().is_empty()
                && !c.brief.trim().is_empty()
                && !c.acceptance.trim().is_empty(),
            "Task {n} needs a title, a brief and a done-when line."
        );
        text(&c.title, 80, "A task title")?;
        text(&c.brief, 4000, "A task brief")?;
        text(&c.acceptance, 1000, "A done-when line")?;
        ensure!(
            !c.owns.is_empty(),
            "Task {n} must list the files it changes."
        );
        for p in c.owns.iter_mut().chain(c.reads.iter_mut()) {
            *p = norm(p.trim()).to_string();
            ensure!(
                !p.is_empty()
                    && p.len() <= 160
                    && !p.starts_with('/')
                    && !p.contains(['\0', '\\', '\n'])
                    && p.split('/').all(|x| x != ".."),
                "Task {n} lists an invalid path."
            );
        }
        items(&c.owns, 12, 160, "changed paths")?;
        items(&c.reads, 12, 160, "paths to read")?;
        let agent = NAMES
            .iter()
            .find(|x| x.eq_ignore_ascii_case(c.agent.trim()))
            .with_context(|| format!("Task {n} names an unknown agent."))?;
        c.agent = if agents.contains(agent) {
            agent.to_string()
        } else {
            agents
                .first()
                .context("No signed-in agent can run this plan.")?
                .to_string()
        };
        let mut mine = HashSet::new();
        for a in &c.after {
            ensure!(
                seen.contains(a) && mine.insert(*a),
                "Task {n} can only wait for tasks listed before it."
            );
        }
        ensure!(!seen.contains(&n), "Each task needs its own number.");
        seen.push(n);
    }
    let cards = &plan.cards;
    let all: Vec<HashSet<u8>> = cards
        .iter()
        .enumerate()
        .map(|(i, _)| reach(cards, i))
        .collect();
    for (i, a) in cards.iter().enumerate() {
        for (j, b) in cards.iter().enumerate().skip(i + 1) {
            if all[j].contains(&a.id) || all[i].contains(&b.id) {
                continue;
            }
            if let Some((x, _)) = a
                .owns
                .iter()
                .flat_map(|x| b.owns.iter().map(move |y| (x, y)))
                .find(|(x, y)| overlap(x, y))
            {
                bail!(
                    "Tasks {} and {} can run at the same time but both change {x}. Make one wait for the other.",
                    a.id,
                    b.id
                );
            }
        }
    }
    Ok(plan)
}
/// A question from untrusted output: short text, or a ChoicePicker with 2 to 6 distinct choices,
/// rewritten to the exact component the chat renderer accepts so nothing else rides along.
fn question(q: &mut V) -> Result<()> {
    if let Some(t) = q.as_str() {
        return text(t, 500, "A question");
    }
    let plain = |v: &V, max: usize| {
        v.as_str().is_some_and(|t| {
            !t.trim().is_empty()
                && t.chars().count() <= max
                && !t.chars().any(|c| {
                    c.is_control()
                        || ('\u{202a}'..='\u{202e}').contains(&c)
                        || ('\u{2066}'..='\u{2069}').contains(&c)
                })
        })
    };
    let options = list(&q["options"]);
    let distinct = |k: &str| {
        options
            .iter()
            .map(|o| s(&o[k]))
            .collect::<HashSet<_>>()
            .len()
            == options.len()
    };
    ensure!(
        q["component"] == "ChoicePicker"
            && plain(&q["label"], 360)
            && (2..=6).contains(&options.len())
            && options
                .iter()
                .all(|o| plain(&o["label"], 160) && plain(&o["value"], 100))
            && distinct("label")
            && distinct("value"),
        "Each question needs a label and 2 to 6 different choices."
    );
    let options: Vec<V> = options
        .iter()
        .map(|o| json!({"label":o["label"],"value":o["value"]}))
        .collect();
    *q = json!({"id":"root","component":"ChoicePicker","label":q["label"],"options":options,"value":[]});
    Ok(())
}
/// Every task this one waits for, directly or through others.
fn reach(cards: &[Card], i: usize) -> HashSet<u8> {
    let mut out = HashSet::new();
    let mut todo = cards[i].after.clone();
    while let Some(n) = todo.pop() {
        if out.insert(n) {
            if let Some(c) = cards.iter().find(|c| c.id == n) {
                todo.extend(&c.after)
            }
        }
    }
    out
}

/// The worker's prompt from its card. Rust adds the usual task footer when the run starts.
pub fn brief(plan: &Plan, c: &Card) -> String {
    let mut t = c.brief.trim().to_string();
    if let [l] = &plan.looks[..] {
        t += &format!("\n\nDesign ({}):\n{}", l.name.trim(), l.brief.trim());
    }
    for (head, rows) in [
        ("Decisions:", &plan.decisions),
        ("Change only:", &c.owns),
        ("Read first:", &c.reads),
    ] {
        if !rows.is_empty() {
            t += &format!("\n\n{head}\n");
            t += &rows
                .iter()
                .map(|x| format!("- {x}"))
                .collect::<Vec<_>>()
                .join("\n");
        }
    }
    t + &format!("\n\nDone when: {}", c.acceptance.trim())
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: &[&str] = &NAMES;
    fn card(id: u8, owns: &[&str], after: &[u8]) -> V {
        json!({"id":id,"title":format!("Task {id}"),"brief":"Build it.","owns":owns,"reads":["README.md"],
            "acceptance":"It shows.","after":after,"tier":"Quick","agent":"codex"})
    }
    fn plan(cards: Vec<V>) -> String {
        json!({"goal":"Resume site","decisions":["Plain HTML"],"check":"python3 scripts/check_site.py","cards":cards}).to_string()
    }
    fn err(reply: &str) -> String {
        parse(reply, ALL).unwrap_err().to_string()
    }
    #[test]
    fn long_decisions_from_a_real_planner_fit_until_their_total_is_too_big() {
        let with = |decisions: Vec<String>| {
            json!({"goal":"Resume site","decisions":decisions,"check":"python3 scripts/check_site.py","cards":[card(1, &["index.html"], &[])]}).to_string()
        };
        assert!(parse(&with(vec!["x".repeat(430); 9]), ALL).is_ok());
        assert!(err(&with(vec!["x".repeat(601)])).contains("decisions"));
        assert!(err(&with(vec!["x".repeat(500); 13])).contains("All decisions together"));
    }
    #[test]
    fn a_valid_plan_is_read_and_normalized() {
        let p = parse(
            &plan(vec![
                card(1, &["./index.html", "scripts/check_site.py"], &[]),
                card(2, &["styles.css"], &[1]),
                card(3, &["assets/"], &[1]),
            ]),
            ALL,
        )
        .unwrap();
        assert_eq!(p.cards.len(), 3);
        assert_eq!(p.cards[0].owns[0], "index.html");
        assert_eq!(p.cards[2].owns[0], "assets");
        assert_eq!(
            (p.cards[0].tier, p.cards[0].agent.as_str()),
            (Tier::Quick, "Codex")
        );
    }
    #[test]
    fn a_fenced_reply_with_prose_is_read() {
        let reply = format!(
            "Here is the plan {{roughly}}.\n```json\n{}\n```\nDone.",
            plan(vec![card(1, &["index.html"], &[])])
        );
        assert_eq!(parse(&reply, ALL).unwrap().cards[0].title, "Task 1");
        assert!(err("I could not plan this.").contains("No plan"));
    }
    #[test]
    fn ids_must_be_unique_and_one_to_five() {
        for cards in [
            vec![card(0, &["a"], &[])],
            vec![card(6, &["a"], &[])],
            vec![card(1, &["a"], &[]), card(1, &["b"], &[])],
        ] {
            assert!(parse(&plan(cards), ALL).is_err());
        }
        let six = (1..=6).map(|i| card(i.min(5), &["x"], &[])).collect();
        assert!(err(&plan(six)).contains("one to five"));
        assert!(err(&plan(vec![])).contains("one to five"));
        let asks = json!({"questions":["Which sections?"],"cards":[]}).to_string();
        assert_eq!(parse(&asks, ALL).unwrap().questions.len(), 1);
    }
    #[test]
    fn choice_questions_are_reduced_to_the_bare_component() {
        let ask =
            |q: V| json!({"questions":[q],"cards":[card(1, &["index.html"], &[])]}).to_string();
        let pick = json!({"component":"ChoicePicker","label":"How many pages?","variant":"mutuallyExclusive",
            "options":[{"label":"One page","value":"one","action":{"open":"https://x"}},{"label":"Separate pages","value":"many"}]});
        assert_eq!(
            parse(&ask(pick.clone()), ALL).unwrap().questions[0],
            json!({"id":"root","component":"ChoicePicker","label":"How many pages?","value":[],
                "options":[{"label":"One page","value":"one"},{"label":"Separate pages","value":"many"}]})
        );
        let mut one = pick.clone();
        one["options"] = json!([{"label":"Only","value":"a"}]);
        let mut twins = pick.clone();
        twins["options"] = json!([{"label":"Same","value":"a"},{"label":"Same","value":"b"}]);
        let mut hidden = pick.clone();
        hidden["label"] = json!("Pick\u{202e}one");
        let mut other = pick;
        other["component"] = json!("Button");
        for q in [one, twins, hidden, other] {
            assert!(err(&ask(q)).contains("2 to 6 different choices"));
        }
    }
    #[test]
    fn after_refers_only_to_earlier_tasks_so_cycles_fail() {
        assert!(
            err(&plan(vec![card(1, &["a"], &[2]), card(2, &["b"], &[1])])).contains("before it")
        );
        assert!(err(&plan(vec![card(1, &["a"], &[1])])).contains("before it"));
        assert!(
            err(&plan(vec![card(1, &["a"], &[]), card(2, &["b"], &[1, 1])])).contains("before it")
        );
        assert!(err(&plan(vec![card(1, &["a"], &[9])])).contains("before it"));
    }
    #[test]
    fn parallel_tasks_must_own_different_paths() {
        let e = err(&plan(vec![
            card(1, &["index.html"], &[]),
            card(2, &["./index.html"], &[]),
        ]));
        assert!(e.contains("Tasks 1 and 2"), "{e}");
        assert!(parse(
            &plan(vec![card(1, &["src"], &[]), card(2, &["src/app.js"], &[])]),
            ALL
        )
        .is_err());
        assert!(parse(
            &plan(vec![
                card(1, &["src/*.css"], &[]),
                card(2, &["src/app.js"], &[])
            ]),
            ALL
        )
        .is_err());
        // Waiting, even through another task, makes sharing safe.
        let chain = vec![
            card(1, &["index.html"], &[]),
            card(2, &["a.css"], &[1]),
            card(3, &["index.html"], &[2]),
        ];
        assert!(parse(&plan(chain), ALL).is_ok());
        // Siblings that both wait for 1 still run together.
        let siblings = vec![
            card(1, &["x"], &[]),
            card(2, &["index.html"], &[1]),
            card(3, &["index.html"], &[1]),
        ];
        assert!(err(&plan(siblings)).contains("Tasks 2 and 3"));
        assert!(parse(
            &plan(vec![card(1, &["src/a"], &[]), card(2, &["src/ab"], &[])]),
            ALL
        )
        .is_ok());
    }
    #[test]
    fn lengths_and_paths_are_capped() {
        let mut long = card(1, &["a"], &[]);
        long["title"] = json!("x".repeat(81));
        assert!(err(&plan(vec![long])).contains("title"));
        let mut brief = card(1, &["a"], &[]);
        brief["brief"] = json!("x".repeat(4001));
        assert!(parse(&plan(vec![brief]), ALL).is_err());
        let questions = json!({"questions":["a","b","c","d"],"cards":[]}).to_string();
        assert!(parse(&questions, ALL).is_err());
        for bad in ["/etc/passwd", "../up", "a/../../b", ""] {
            assert!(
                parse(&plan(vec![card(1, &[bad], &[])]), ALL).is_err(),
                "{bad}"
            );
        }
        assert!(parse(&plan(vec![card(1, &[], &[])]), ALL).is_err());
    }
    #[test]
    fn unknown_agents_and_tiers_fail_and_unavailable_agents_move() {
        let mut agent = card(1, &["a"], &[]);
        agent["agent"] = json!("Gemini");
        assert!(err(&plan(vec![agent])).contains("unknown agent"));
        let mut tier = card(1, &["a"], &[]);
        tier["tier"] = json!("turbo");
        assert!(parse(&plan(vec![tier]), ALL).is_err());
        let p = parse(&plan(vec![card(1, &["a"], &[])]), &["Claude"]).unwrap();
        assert_eq!(p.cards[0].agent, "Claude");
        assert!(parse(&plan(vec![card(1, &["a"], &[])]), &[]).is_err());
    }
    #[test]
    fn scope_flags_files_outside_the_card_and_the_check_script() {
        let r = |owns: V, files: &[&str]| json!({"owns":owns,"files":files.iter().map(|f| json!({"path":f})).collect::<Vec<_>>()});
        let check = "python3 ./scripts/check_site.py --strict";
        assert!(outside(
            &r(
                json!(["styles.css", "assets"]),
                &["styles.css", "assets/a.png"]
            ),
            check
        )
        .is_empty());
        assert_eq!(
            outside(
                &r(
                    json!(["styles.css"]),
                    &["styles.css", "index.html", "scripts/check_site.py"]
                ),
                check
            ),
            ["index.html", "scripts/check_site.py"]
        );
        // A card may change the check script only when it names that exact file.
        assert!(outside(
            &r(json!(["scripts/check_site.py"]), &["scripts/check_site.py"]),
            check
        )
        .is_empty());
        assert_eq!(
            outside(
                &r(json!(["scripts/*.py"]), &["scripts/check_site.py"]),
                check
            ),
            ["scripts/check_site.py"]
        );
        assert!(outside(
            &r(json!(["src/**/*.css"]), &["src/a.css", "src/x/y.css"]),
            ""
        )
        .is_empty());
        let mut moved = r(json!(["new.txt"]), &["new.txt"]);
        moved["_renames"] = json!([[["old.txt", "1"], ["new.txt", "2"]]]);
        assert_eq!(outside(&moved, ""), ["old.txt"]);
    }
    #[test]
    fn the_worker_prompt_comes_from_the_card() {
        let p = parse(&plan(vec![card(1, &["index.html"], &[])]), ALL).unwrap();
        assert_eq!(
            brief(&p, &p.cards[0]),
            "Build it.\n\nDecisions:\n- Plain HTML\n\nChange only:\n- index.html\n\nRead first:\n- README.md\n\nDone when: It shows."
        );
        let text = prompt("Create a resume website", "");
        assert!(
            text.starts_with("# Plan the work")
                && text.ends_with("Request:\nCreate a resume website")
        );
        assert!(text.contains("no check yet"));
    }
    #[test]
    fn a_kept_look_reaches_every_worker_and_looks_are_bounded() {
        let with = |looks: V| {
            json!({"goal":"Resume site","looks":looks,"cards":[card(1, &["index.html"], &[])]})
                .to_string()
        };
        let calm = json!({"name":"Calm","brief":"Two columns, serif headings, sand background."});
        let p = parse(&with(json!([calm])), ALL).unwrap();
        assert!(brief(&p, &p.cards[0]).starts_with(
            "Build it.\n\nDesign (Calm):\nTwo columns, serif headings, sand background.\n\nChange only:"
        ));
        // Three offered looks wait for the person's choice, so none reaches a worker yet.
        let three = parse(&with(json!([calm, calm, calm])), ALL).unwrap();
        assert!(!brief(&three, &three.cards[0]).contains("Design"));
        assert!(err(&with(json!([calm, calm, calm, calm]))).contains("up to 3 looks"));
        assert!(err(&with(json!([{"name":"Bold","brief":"x".repeat(801)}]))).contains("look brief"));
        assert!(err(&with(json!([{"name":"","brief":"Big type"}]))).contains("name and a brief"));
    }
}
