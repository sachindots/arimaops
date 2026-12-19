use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    ffi::OsStr,
    fs,
    io::Read,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant, UNIX_EPOCH},
};

const MAX_BYTES: u64 = 4 * 1024 * 1024;
const MAX_PATHS: usize = 120;
const TIMEOUT: Duration = Duration::from_secs(12);

#[derive(Default, Debug, Serialize)]
pub struct Change {
    pub code: String,
    pub path: String,
}

#[derive(Default, Debug, Serialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub branch: String,
    pub head: String,
    pub ahead: u32,
    pub behind: u32,
    pub tracked: bool,
    pub staged: usize,
    pub modified: usize,
    pub untracked: usize,
    pub conflicts: usize,
    pub total: usize,
    pub files: Vec<Change>,
    pub version: String,
    pub error: Option<&'static str>,
}

pub fn roots(paths: Vec<PathBuf>) -> Result<Vec<PathBuf>, String> {
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    for path in paths {
        let root = path
            .canonicalize()
            .map_err(|_| format!("Cannot open {}", path.display()))?;
        if !root.join(".git").exists() {
            return Err(format!(
                "Choose a Git worktree root with a .git entry: {}",
                root.display()
            ));
        }
        if seen.insert(root.clone()) {
            result.push(root);
        }
    }
    if result.is_empty() || result.len() > 12 {
        return Err("Choose between 1 and 12 trusted Git worktrees.".into());
    }
    Ok(result)
}

// Drain stdout while waiting, so a large status cannot block every other monitor.
fn status(root: &Path) -> Result<Vec<u8>, &'static str> {
    if !root.join(".git").exists() || root.canonicalize().ok().as_deref() != Some(root) {
        return Err("Worktree moved or unavailable. Check the selected folder.");
    }
    let mut command = Command::new("git");
    for (key, _) in std::env::vars_os() {
        if key.as_bytes().starts_with(b"GIT_") {
            command.env_remove(key);
        }
    }
    let mut child = command
        .current_dir(root)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .args([
            "--no-optional-locks",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.untrackedCache=false",
            "status",
            "--porcelain=v2",
            "--branch",
            "-z",
            "--no-renames",
            "--untracked-files=normal",
            "--ignore-submodules=all",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Cannot run Git. Check your PATH and worktree.")?;
    let mut stdout = child.stdout.take().unwrap().take(MAX_BYTES + 1);
    let reader = thread::spawn(move || {
        let mut buf = Vec::new();
        stdout.read_to_end(&mut buf).map(|_| buf)
    });
    let start = Instant::now();
    let exit = loop {
        match child.try_wait() {
            Ok(Some(code)) => break code,
            Ok(None) if start.elapsed() < TIMEOUT => thread::sleep(Duration::from_millis(30)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Git timed out. Check this worktree manually.");
            }
        }
    };
    let bytes = reader
        .join()
        .ok()
        .and_then(Result::ok)
        .ok_or("Cannot read Git status.")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Git status exceeds the 4 MiB safety limit.");
    }
    if !exit.success() {
        return Err("Git status failed. Check access and run git status in this worktree.");
    }
    Ok(bytes)
}

fn display(raw: &[u8]) -> String {
    String::from_utf8_lossy(raw)
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}') {
                c.escape_default().to_string()
            } else {
                c.to_string()
            }
        })
        .collect()
}

fn parse(root: &Path, data: &[u8]) -> Result<Project, &'static str> {
    let mut p = Project::default();
    let mut revision = Sha256::new();
    revision.update(data);
    for row in data.split(|&b| b == 0).filter(|s| !s.is_empty()) {
        if let Some(header) = row.strip_prefix(b"# ") {
            let s = String::from_utf8_lossy(header);
            if let Some(head) = s.strip_prefix("branch.oid ") {
                p.head = if head == "(initial)" {
                    "unborn".into()
                } else {
                    head.chars().take(8).collect()
                };
            } else if let Some(branch) = header.strip_prefix(b"branch.head ") {
                p.branch = display(branch);
            } else if let Some(ab) = s.strip_prefix("branch.ab +") {
                if let Some((a, b)) = ab.split_once(" -") {
                    p.tracked = true;
                    p.ahead = a.parse().unwrap_or_default();
                    p.behind = b.parse().unwrap_or_default();
                }
            }
            continue;
        }
        let (code, path) = if let Some(path) = row.strip_prefix(b"? ") {
            p.untracked += 1;
            ("??".to_owned(), path)
        } else {
            let fields = match row[0] {
                b'1' => 9,
                b'u' => 11,
                _ => return Err("Unknown Git status record."),
            };
            let cols: Vec<_> = row.splitn(fields, |&b| b == b' ').collect();
            if cols.len() != fields || cols[1].len() != 2 {
                return Err("Incomplete Git status record.");
            }
            if row[0] == b'u' {
                p.conflicts += 1;
            } else {
                p.staged += usize::from(cols[1][0] != b'.');
                p.modified += usize::from(cols[1][1] != b'.');
            }
            (display(cols[1]), cols[fields - 1])
        };
        p.total += 1;
        // A lightweight change hint, never an integrity proof or permission to edit.
        if let Ok(meta) = fs::symlink_metadata(root.join(OsStr::from_bytes(path))) {
            revision.update(meta.len().to_le_bytes());
            if let Ok(ts) = meta.modified() {
                revision.update(
                    ts.duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos()
                        .to_le_bytes(),
                );
            }
        }
        if p.files.len() < MAX_PATHS || row[0] == b'u' {
            p.files.push(Change {
                code,
                path: display(path),
            });
        }
    }
    if p.branch.is_empty() || p.head.is_empty() {
        return Err("No Git branch information.");
    }
    p.files.sort_by_key(|f| {
        !matches!(
            f.code.as_str(),
            "DD" | "AU" | "UD" | "UA" | "DU" | "AA" | "UU"
        )
    });
    p.files.truncate(MAX_PATHS);
    p.version = format!("{:x}", revision.finalize())[..16].to_owned();
    Ok(p)
}

pub fn scan(root: &Path) -> Project {
    let mut p = status(root)
        .and_then(|data| parse(root, &data))
        .unwrap_or_else(|error| Project {
            error: Some(error),
            ..Default::default()
        });
    p.name = display(root.file_name().unwrap_or_default().as_bytes());
    p.id = format!("{:x}", Sha256::digest(root.as_os_str().as_bytes()))[..16].to_string();
    p
}
