use crate::{common::*, monitor, process};
use std::os::unix::ffi::OsStrExt;
pub fn desktop_path() {
    let mut paths: Vec<_> = env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .filter(|p| p.is_absolute())
        .collect();
    let mut node: Vec<_> = home()
        .join(".nvm/versions/node")
        .read_dir()
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    node.sort_by_key(|p| {
        std::cmp::Reverse(
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .trim_start_matches('v')
                .split('.')
                .filter_map(|s| s.parse::<u32>().ok())
                .collect::<Vec<_>>(),
        )
    });
    for p in [home().join(".local/bin"), home().join(".cargo/bin")]
        .into_iter()
        .chain(node.iter().map(|p| p.join("bin")))
    {
        if p.is_dir() && !paths.contains(&p) {
            paths.push(p)
        }
    }
    if let Ok(path) = env::join_paths(paths) {
        env::set_var("PATH", path)
    }
}
pub fn template(n: &str) -> bool {
    matches!(
        n,
        ".env.example" | ".env.sample" | ".env.template" | ".env.dist"
    )
}
pub fn cached(name: &str) -> bool {
    name.to_lowercase().split('/').any(|n| {
        matches!(
            n,
            "__pycache__" | "node_modules" | ".venv" | ".pytest_cache"
        ) || n.ends_with(".pyc")
    })
}
pub fn allowed(name: &str) -> bool {
    name.chars().count() <= 4096
        && name.to_lowercase().split('/').all(|n| {
            !matches!(
                n,
                "" | "."
                    | ".."
                    | ".git"
                    | "id_rsa"
                    | "id_ed25519"
                    | ".netrc"
                    | ".npmrc"
                    | "credentials.json"
                    | ".ssh"
                    | ".aws"
                    | ".gnupg"
            ) && (!n.starts_with(".env") || template(n))
                && ![".key", ".pem", ".p12", ".pfx"]
                    .iter()
                    .any(|x| n.ends_with(x))
                && !n.chars().any(|c| {
                    c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                })
        })
}
pub fn identity(p: &Path) -> Result<String> {
    let m = p.symlink_metadata()?;
    let g = p.join(".git").symlink_metadata()?;
    ensure!(
        m.is_dir() && p.canonicalize()? == p && (g.is_dir() || g.is_file()),
        "Choose the original Git project."
    );
    Ok(format!("{}.{}:{}.{}", m.dev(), m.ino(), g.dev(), g.ino()))
}
pub fn git_cmd(root: &Path) -> Command {
    let mut c = Command::new("git");
    for (k, _) in env::vars_os() {
        if k.as_bytes().starts_with(b"GIT_") {
            c.env_remove(k);
        }
    }
    c.current_dir(root)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("LC_ALL", "C")
        .args([
            "--no-optional-locks",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.hooksPath=/dev/null",
        ]);
    c
}
pub fn author(cmd: &mut Command) -> &mut Command {
    for role in ["AUTHOR", "COMMITTER"] {
        cmd.env(format!("GIT_{role}_NAME"), "ArimaOps")
            .env(format!("GIT_{role}_EMAIL"), "arimaops@localhost");
    }
    cmd
}
pub fn output(cmd: &mut Command, input: &[u8]) -> Result<Vec<u8>> {
    let (code, out, err) = process::capture(cmd, input, 60, 256 << 20)?;
    ensure!(code == 0, "Git failed. {}", limit(&utf8(&err), 300));
    Ok(out)
}
pub fn git(root: &Path, args: &[&str]) -> Result<String> {
    Ok(String::from_utf8(output(git_cmd(root).args(args), &[])?)?
        .trim_end_matches('\n')
        .into())
}
pub fn id(p: &Path) -> String {
    hash(p.as_os_str().as_bytes())[..16].to_string()
}
pub fn no_links(path: &Path) -> Result<()> {
    for p in path.ancestors() {
        ensure!(!p.is_symlink(), "Choose a path without symbolic links.")
    }
    Ok(())
}
pub fn initialize(root: &Path, commit: bool) -> Result<()> {
    ensure!(
        root.canonicalize()? == root && root.read_dir()?.next().is_none(),
        "Choose an empty folder for a new Git project."
    );
    git(root, &["init", "-q", "--template=", "-b", "main"])?;
    if commit {
        fs::File::create_new(root.join(".gitignore"))?
            .write_all(b"__pycache__\n*.pyc\nnode_modules\n.venv\n.pytest_cache\n.env\n")?;
        git(root, &["add", "-f", "--", ".gitignore"])?;
        let mut cmd = git_cmd(root);
        if ["user.name", "user.email"]
            .iter()
            .any(|k| git(root, &["config", "--get", k]).is_err())
        {
            author(&mut cmd);
        }
        output(
            cmd.args(["commit", "--no-gpg-sign", "-qm", "Initial commit"]),
            &[],
        )?;
    }
    Ok(())
}
#[derive(Clone)]
pub struct Projects {
    pub items: Vec<(String, PathBuf, String)>,
    pub parent: PathBuf,
}
impl Projects {
    pub fn new(db: &Connection, roots: &[PathBuf]) -> Result<Self> {
        db.execute_batch("CREATE TABLE IF NOT EXISTS folders(id TEXT PRIMARY KEY,path TEXT UNIQUE,identity TEXT);
CREATE TABLE IF NOT EXISTS project_settings(key TEXT PRIMARY KEY,value TEXT);")?;
        let mut items = Vec::new();
        if roots.is_empty() {
            for row in db
                .prepare("SELECT id,path,identity FROM folders ORDER BY rowid")?
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        PathBuf::from(r.get::<_, String>(1)?),
                        r.get(2)?,
                    ))
                })?
            {
                let row = row?;
                ensure!(row.0 == id(&row.1), "Invalid project registry.");
                items.push(row);
            }
        } else {
            for p in roots {
                let p = p.canonicalize()?;
                let key = id(&p);
                if !items.iter().any(|x| x.0 == key) {
                    items.push((key, p.clone(), identity(&p)?))
                }
            }
        }
        ensure!(items.len() <= 12, "Open up to 12 projects.");
        let parent = db
            .query_row(
                "SELECT value FROM project_settings WHERE key='parent'",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join("Projects"));
        Ok(Self { items, parent })
    }
    pub fn has(&self, k: &str) -> bool {
        self.items.iter().any(|x| x.0 == k)
    }
    pub fn root(&self, k: &str) -> Result<PathBuf> {
        let (_, p, m) = self
            .items
            .iter()
            .find(|x| x.0 == k)
            .context("Choose an open project.")?;
        ensure!(
            identity(p).ok().as_ref() == Some(m),
            "Folder moved or replaced. Disconnect it and reopen the trusted folder."
        );
        Ok(p.clone())
    }
    pub fn scan(&self) -> Vec<V> {
        self.items
            .iter()
            .map(|(k, p, _)| match self.root(k) {
                Ok(root) => json!(monitor::scan(&root)),
                Err(_) => json!({
                    "id":k,"name":p.file_name().unwrap_or_default().to_string_lossy(),
                    "error":"Folder moved or replaced. Reopen it from Projects.",
                    "branch":"","head":"","total":0,"files":[],"conflicts":0,"version":""
                }),
            })
            .collect()
    }
    fn capacity(&self, db: &Connection, k: &str) -> Result<()> {
        ensure!(
            (self.has(k) || self.items.len() < 12)
                && db.query_row("SELECT count(*) FROM folders WHERE id!=?", [k], |r| r
                    .get::<_, usize>(0))?
                    < 12,
            "Disconnect a project before adding another. The limit is 12."
        );
        Ok(())
    }
    pub fn attach(&mut self, db: &Connection, p: PathBuf, init: bool) -> Result<String> {
        let k = id(&p);
        self.capacity(db, &k)?;
        if self.has(&k) {
            self.root(&k)?;
        }
        if init {
            initialize(&p, false)?;
        }
        let m = identity(&p)?;
        let row = monitor::scan(&p);
        ensure!(
            row.error.is_none() && row.id == k && identity(&p)? == m,
            "Cannot open this Git worktree."
        );
        db.execute(
            "INSERT OR REPLACE INTO folders VALUES(?,?,?)",
            params![k, p.to_str().context("Invalid path")?, m],
        )?;
        self.items.retain(|x| x.0 != k);
        self.items.push((k.clone(), p, m));
        Ok(k)
    }
    pub fn create(&mut self, db: &Connection, name: &str, folder: &str) -> Result<String> {
        ensure!(
            allowed(name)
                && name.trim() == name
                && !name.starts_with('.')
                && !name.contains(['/', '\\'])
                && !folder.split('/').any(|x| x == "..")
                && !folder.contains('\0'),
            "Choose a project name and a local folder without path shortcuts."
        );
        self.capacity(db, "")?;
        let parent = if folder.is_empty() {
            self.parent.clone()
        } else if let Some(name) = folder.strip_prefix("~/") {
            home().join(name)
        } else {
            PathBuf::from(folder)
        };
        ensure!(parent.is_absolute(), "Use an absolute path.");
        let root = parent.join(name);
        no_links(&root)?;
        fs::create_dir_all(&root)?;
        initialize(&root, true)?;
        let key = self.attach(db, root, false)?;
        db.execute(
            "INSERT OR REPLACE INTO project_settings VALUES('parent',?)",
            [parent.to_string_lossy()],
        )?;
        self.parent = parent;
        Ok(key)
    }
    pub fn detach(&mut self, db: &Connection, k: &str) -> Result<()> {
        ensure!(self.has(k), "Already disconnected.");
        db.execute("DELETE FROM folders WHERE id=?", [k])?;
        self.items.retain(|x| x.0 != k);
        Ok(())
    }
}
#[test]
fn membership() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Connection::open_in_memory()?;
    let mut p = Projects::new(&db, &[])?;
    let folder = dir.path().to_str().unwrap();
    let k = p.create(&db, "First app", folder)?;
    assert!(p.create(&db, "First app", folder).is_err());
    assert!(p.create(&db, "../x", folder).is_err());
    let root = p.root(&k)?;
    assert_eq!(git(&root, &["rev-list", "--count", "HEAD"])?, "1");
    assert!(Projects::new(&db, &[])?.has(&k));
    fs::rename(&root, dir.path().join("other"))?;
    fs::create_dir(&root)?;
    initialize(&root, false)?;
    assert!(p.root(&k).is_err());
    assert!(p.scan()[0]["error"].is_string());
    p.detach(&db, &k)?;
    assert!(Projects::new(&db, &[])?.items.is_empty());
    Ok(())
}
#[test]
fn protected() {
    for n in [
        "",
        ".env",
        "a/.EnV.local",
        "x/.ssh/a",
        "../x",
        "/tmp",
        "a.PEM",
        "foo/.git/b",
        "x\u{202e}",
    ] {
        assert!(!allowed(n))
    }
    assert!(allowed(".env.example"));
    assert!(allowed("தமிழ்"));
}
