use crate::{common::*, editor};
pub const ORIGINAL: &str = r#"import csv


def export(rows, stream):
    writer = csv.writer(stream, lineterminator="\n")
    for index, row in enumerate(rows):
        if index == 0:
            writer.writerow(["id", "name"])
        writer.writerow(row)
"#;
const FIX: &str = "writer.writerow([\"id\", \"name\"])\nfor row in rows:\n    writer.writerow(row)";
pub fn brief() -> String {
    format!("Fix this empty CSV export bug. Keep quoting and streaming. Return ONLY the replacement lines after writer = csv.writer(...). No commentary or markdown. Use one to three statements. Allowed statements are writer.writerow([\"id\", \"name\"]), writer.writerows(rows), or for row in rows: followed by an indented writer.writerow(row). Write the header once before consuming rows. Traverse rows exactly once.\n\n{ORIGINAL}")
}
enum Op {
    Header(String, String),
    Rows,
    Original,
}
fn parse(text: &str) -> Result<(String, Vec<Op>)> {
    ensure!(text.len() <= 800, "Answer exceeded the exercise limit.");
    let re = regex::Regex::new(
        r#"^writer\.writerow\(\[["']([a-zA-Z]{1,20})["'],\s*["']([a-zA-Z]{1,20})["']\]\)$"#,
    )?;
    let mut lines = text.trim().lines().map(str::trim);
    let mut source = ORIGINAL.split("    for index").next().unwrap().to_owned();
    let mut ops = vec![];
    let mut rows = false;
    while let Some(line) = lines.next() {
        if line.is_empty() {
            continue;
        }
        if let Some(m) = re.captures(line) {
            source += &format!("    writer.writerow([\"{}\", \"{}\"])\n", &m[1], &m[2]);
            ops.push(Op::Header(m[1].into(), m[2].into()));
        } else {
            ensure!(!rows, "Multiple passes would duplicate records.");
            rows = true;
            if line == "writer.writerows(rows)" {
                source += "    writer.writerows(rows)\n"
            } else if line == "for row in rows:" && lines.next() == Some("writer.writerow(row)") {
                source += "    for row in rows:\n        writer.writerow(row)\n"
            } else {
                bail!("Unsupported CSV statement. Nothing ran.")
            }
            ops.push(Op::Rows)
        }
    }
    ensure!((1..=3).contains(&ops.len()), "Expected 1–3 CSV operations.");
    Ok((source, ops))
}
fn export(ops: &[Op], rows: &[[&str; 2]]) -> Result<String> {
    let mut writer = csv::Writer::from_writer(vec![]);
    for op in ops {
        match op {
            Op::Header(a, b) => writer.write_record([a, b])?,
            Op::Original => {
                for (i, row) in rows.iter().enumerate() {
                    if i == 0 {
                        writer.write_record(["id", "name"])?
                    }
                    writer.write_record(row)?
                }
            }
            Op::Rows => {
                writer.flush()?;
                ensure!(writer.get_ref() == b"id,name\n", "Header was buffered.");
                for row in rows {
                    writer.write_record(row)?
                }
            }
        }
    }
    Ok(String::from_utf8(writer.into_inner()?)?)
}
fn verify(ops: &[Op]) -> Result<()> {
    ensure!(export(ops, &[])? == "id,name\n", "Wrong empty header.");
    ensure!(
        export(ops, &[["1", "Ada, A"], ["2", "Lin"]])? == "id,name\n1,\"Ada, A\"\n2,Lin\n",
        "Wrong CSV output."
    );
    let rows = [
        ["1", "A, B"],
        ["2", "Say \"hello\""],
        ["3", "முதல்\nsecond"],
        ["4", ""],
    ];
    let text = export(ops, &rows)?;
    let records = csv::Reader::from_reader(text.as_bytes())
        .records()
        .collect::<csv::Result<Vec<_>>>()?;
    ensure!(
        records.len() == rows.len() && records.iter().zip(rows).all(|(a, b)| a.iter().eq(b)),
        "Repeated, missing or changed records."
    );
    Ok(())
}
#[derive(Default)]
pub struct Trial {
    approval: Option<(String, String)>,
    pub candidate: String,
}
impl Trial {
    pub fn run(&mut self, answer: Option<&str>) -> Result<V> {
        self.approval = None;
        let before = export(&[Op::Original], &[])?;
        ensure!(
            before.is_empty(),
            "Could not reproduce the expected mismatch."
        );
        let (source, ops) = parse(answer.unwrap_or(FIX))?;
        verify(&ops)?;
        let ticket = token();
        let digest = hash(&source);
        let proof = json!({"status":"ready","ticket":ticket,"base":hash(ORIGINAL),"candidate":digest,"tests":hash(include_str!("trial.rs")),"before":"Expected 'id,name\\n', received ''","checks":["Empty input emits exactly one header.","Header precedes input. Both rows and quoted commas are preserved."],"diff":editor::diff("export.py",ORIGINAL,&source)?});
        self.approval = Some((ticket, digest));
        self.candidate = source;
        Ok(proof)
    }
    pub fn accept(&mut self, ticket: &str) -> Result<V> {
        let (k, d) = self.approval.take().context("Approval expired.")?;
        ensure!(
            ticket == k && hash(&self.candidate) == d,
            "The exercise changed. Check again."
        );
        Ok(json!({"status":"accepted","version":d}))
    }
}
#[test]
fn csv_trial() -> Result<()> {
    let mut trial = Trial::default();
    let result = trial.run(None)?;
    let trace: V = serde_json::from_str(include_str!("../tests/csv-trace.json"))?;
    for k in ["base", "candidate", "checks", "diff", "before"] {
        assert_eq!(result[k], trace[k])
    }
    let key = s(&result["ticket"]);
    trial.accept(key)?;
    assert!(trial.accept(key).is_err());
    for bad in [
        "import os",
        "writer.writerows(rows)",
        "writer.writerows(rows)\nwriter.writerows(rows)",
    ] {
        assert!(trial.run(Some(bad)).is_err())
    }
    Ok(())
}
