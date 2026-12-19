use crate::{common::*, workspace::*};
use std::collections::BTreeSet;
pub const STALE: &str = "The result changed after you opened it. Review it again.";
const CONFLICT: &str = "Your project changed in the same places. Nothing was applied.";
const DIFF: &[&str] = &[
    "diff",
    "--no-ext-diff",
    "--no-textconv",
    "--binary",
    "--no-color",
    "-M",
    "--src-prefix=a/",
    "--dst-prefix=b/",
    "--no-relative",
];
pub fn suggest(root: &Path) -> &'static str {
    let read = |name: &str| {
        let p = root.join(name);
        if p.symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= 160 * 1024 && m.nlink() == 1)
        {
            fs::read_to_string(p).unwrap_or_default()
        } else {
            String::new()
        }
    };
    if serde_json::from_str::<V>(&read("package.json"))
        .is_ok_and(|v| !s(&v["scripts"]["test"]).is_empty())
    {
        return "npm test";
    }
    if root.join("Cargo.toml").is_file() {
        return "cargo test --offline";
    }
    if root.join("go.mod").is_file() {
        return "go test ./...";
    }
    if root.join("pytest.ini").is_file()
        || read("pyproject.toml").contains("[tool.pytest")
        || read("setup.cfg").contains("[tool:pytest]")
        || read("tox.ini").contains("[pytest]")
    {
        return "python3 -m pytest";
    }
    if root.join("tests").is_dir()
        || root.read_dir().into_iter().flatten().flatten().any(|e| {
            let n = e.file_name();
            let n = n.to_string_lossy();
            n.starts_with("test_") && n.ends_with(".py")
        })
    {
        return "python3 -m unittest";
    }
    ""
}
fn raw(root: &Path) -> Result<Command> {
    let mut cmd = git_cmd(root);
    cmd.env(
        "GIT_ATTR_SOURCE",
        git(root, &["hash-object", "-t", "tree", "--stdin"])?,
    )
    .args([
        "-c",
        "core.autocrlf=false",
        "-c",
        "core.fileMode=true",
        "-c",
        "core.sparseCheckout=false",
        "-c",
        "core.ignoreCase=false",
    ]);
    Ok(cmd)
}
// Enumerate against the previous tree, then populate an empty, disposable index with literal paths.
// Never check out the project's HEAD or pass a protected path to git add.
fn tree(root: &Path, base: &str, result: bool) -> Result<(String, Vec<String>)> {
    let dir = tempfile::tempdir()?;
    let index = dir.path().join("index");
    let cmd = || -> Result<Command> {
        let mut c = raw(root)?;
        c.env("GIT_INDEX_FILE", &index);
        Ok(c)
    };
    if !base.is_empty() {
        output(cmd()?.args(["read-tree", base]), &[])?;
    }
    let names = String::from_utf8(output(
        cmd()?.args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ]),
        &[],
    )?)?;
    let mut paths = Vec::new();
    for n in names.split_terminator('\0').collect::<BTreeSet<_>>() {
        let path = n.trim_end_matches('/');
        if !allowed(path) || cached(path) {
            continue;
        }
        let p = root.join(path);
        let m = match p.symlink_metadata() {
            Ok(m) => m,
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                continue
            }
            Err(error) => return Err(error.into()),
        };
        if m.is_dir() {
            ensure!(
                !result || p.join(".git").symlink_metadata().is_err(),
                "The changes include a nested repository."
            );
            continue;
        }
        if !m.is_file() && !m.is_symlink() {
            bail!("Unsupported file type.")
        }
        no_links(p.parent().unwrap())?;
        ensure!(m.nlink() == 1, "The project contains a hard link.");
        paths.extend_from_slice(n.as_bytes());
        paths.push(0);
    }
    let mut omitted = vec![];
    if result {
        for n in git(root, &["ls-files", "--others", "-z"])?.split_terminator('\0') {
            if !allowed(n) && !cached(n) {
                omitted.push(n.to_string())
            }
        }
    }
    output(cmd()?.args(["read-tree", "--empty"]), &[])?;
    if !paths.is_empty() {
        output(
            cmd()?.args([
                "--literal-pathspecs",
                "add",
                "-f",
                "--pathspec-from-file=-",
                "--pathspec-file-nul",
            ]),
            &paths,
        )?;
    }
    let tree = String::from_utf8(output(cmd()?.arg("write-tree"), &[])?)?
        .trim()
        .to_string();
    Ok((tree, omitted))
}
fn changes(root: &Path, base: &str, tree: &str) -> Result<V> {
    let data = String::from_utf8(output(
        git_cmd(root).args(DIFF).args([
            "--no-patch",
            "--raw",
            "--no-abbrev",
            "--numstat",
            "-z",
            base,
            tree,
            "--",
        ]),
        &[],
    )?)?;
    let mut it = data.split('\0').peekable();
    let mut files = vec![];
    let mut renames = vec![];
    let mut modes = json!([{}, {}]);
    while it.peek().is_some_and(|f| f.starts_with(':')) {
        let fields: Vec<_> = it.next().unwrap()[1..].split_whitespace().collect();
        let [old, new, oid, nid, status] = fields[..] else {
            bail!("Invalid Git result.")
        };
        ensure!(
            [old, new]
                .iter()
                .all(|m| matches!(*m, "000000" | "100644" | "100755")),
            "The changes include a link or nested repository."
        );
        let mut path = it.next().context("Missing path.")?;
        ensure!(allowed(path) && !cached(path), "Unsupported file name.");
        if old != "000000" {
            modes[0][path] = json!(old == "100755")
        }
        let change = match status.as_bytes().first() {
            Some(b'M') => "modified",
            Some(b'A') => "added",
            Some(b'D') => "deleted",
            Some(b'R') => {
                let source = path;
                path = it.next().context("Missing target.")?;
                ensure!(allowed(path) && !cached(path), "Unsupported path.");
                renames.push(json!([[source, oid], [path, nid]]));
                "renamed"
            }
            _ => bail!("Unsupported change."),
        };
        if new != "000000" {
            modes[1][path] = json!(new == "100755")
        }
        files.push(json!({"path":path,"change":change}));
    }
    for f in &mut files {
        let mut fields = it.next().context("Missing counts.")?.splitn(3, '\t');
        for key in ["added", "removed"] {
            f[key] = json!(fields
                .next()
                .context("Missing count.")?
                .parse::<usize>()
                .unwrap_or(0))
        }
        let mut path = fields.next().context("Missing name.")?;
        if path.is_empty() {
            it.next();
            path = it.next().context("Missing rename.")?
        }
        ensure!(path == f["path"], "Mismatched records.");
    }
    Ok(json!({"files":files,"tree":tree,"_renames":renames,"_modes":modes}))
}
pub struct Copy {
    pub root: PathBuf,
    pub path: PathBuf,
    reference: String,
}
impl Copy {
    pub fn new(state: &Path, root: PathBuf, id: &str) -> Result<Self> {
        let path = state
            .join("work")
            .join(valid(id)?)
            .join(root.file_name().context("Choose a project.")?);
        no_links(&path)?;
        ensure!(
            !path.starts_with(&root),
            "Choose a project outside workspace storage."
        );
        Ok(Self {
            root,
            path,
            reference: format!("refs/arimaops/{id}"),
        })
    }
    pub fn create(&self) -> Result<String> {
        private(self.path.parent().unwrap().parent().unwrap())?;
        fs::DirBuilder::new()
            .mode(0o700)
            .create(self.path.parent().unwrap())?;
        let result = (|| {
            let head =
                git(&self.root, &["rev-parse", "--verify", "--quiet", "HEAD"]).unwrap_or_default();
            let (t, _) = tree(&self.root, &head, false)?;
            let mut cmd = git_cmd(&self.root);
            author(&mut cmd).args(["commit-tree", &t, "-m", "ArimaOps private copy"]);
            if !head.is_empty() {
                cmd.args(["-p", &head]);
            }
            let base = utf8(&output(&mut cmd, &[])?).trim().to_string();
            git(&self.root, &["update-ref", &self.reference, &base, ""])?;
            output(
                raw(&self.root)?
                    .args(["worktree", "add", "--detach"])
                    .arg(&self.path)
                    .arg(&base),
                &[],
            )?;
            self.validate()?;
            Ok(base)
        })();
        if result.is_err() {
            let _ = self.remove();
        }
        result
    }
    pub fn validate(&self) -> Result<()> {
        let args = ["rev-parse", "--path-format=absolute", "--git-common-dir"];
        ensure!(
            self.path.canonicalize()? == self.path
                && self.path.join(".git").symlink_metadata()?.is_file()
                && git(&self.path, &args)? == git(&self.root, &args)?,
            "The private copy is missing or has moved."
        );
        Ok(())
    }
    pub fn links(&self) -> Result<()> {
        self.validate()?;
        for n in git(
            &self.path,
            &[
                "ls-files",
                "--cached",
                "--others",
                "--exclude-standard",
                "-z",
            ],
        )?
        .split_terminator('\0')
        {
            let p = self.path.join(n);
            if p.is_symlink() {
                ensure!(
                    p.canonicalize()
                        .ok()
                        .and_then(|p| p
                            .strip_prefix(&self.path)
                            .ok()
                            .map(|r| allowed(&r.to_string_lossy())))
                        .unwrap_or(false),
                    "The project contains a link outside the private copy or to a protected file."
                );
            }
        }
        Ok(())
    }
    pub fn remove(&self) -> Result<()> {
        let dir = self.path.parent().unwrap();
        no_links(dir)?;
        let path = self.path.to_str().context("Invalid path.")?;
        if git(&self.root, &["worktree", "remove", "--force", path]).is_err() {
            ensure!(
                !git(&self.root, &["worktree", "list", "--porcelain", "-z"])?
                    .split('\0')
                    .any(|x| x == format!("worktree {path}")),
                "Could not remove this copy."
            );
        }
        git(&self.root, &["update-ref", "-d", &self.reference])?;
        if dir.exists() {
            fs::remove_dir_all(dir)?;
        }
        Ok(())
    }
    pub fn result(&self, base: &str) -> Result<V> {
        self.validate()?;
        let (t, left) = tree(&self.path, base, true)?;
        let mut result = changes(&self.root, base, &t)?;
        merge(
            &mut result,
            json!({"leftOut":left,"suggestedCheck":suggest(&self.path)}),
        );
        Ok(result)
    }
    pub fn patch(&self, base: &str, tree: &str) -> Result<Vec<u8>> {
        output(git_cmd(&self.root).args(DIFF).args([base, tree, "--"]), &[])
    }
    // Derive the receipt from the reviewed blobs, never the owner's index or working files.
    pub fn subset(&self, run: &V, skip: &V) -> Result<V> {
        let files = list(&run["files"]);
        let omitted = skip.as_array().context("Choose files to skip.")?;
        let names: BTreeSet<_> = omitted.iter().map(s).collect();
        let keep: Vec<_> = files
            .iter()
            .filter(|f| !names.contains(s(&f["path"])))
            .collect();
        ensure!(
            !keep.is_empty() && !names.is_empty() && keep.len() + omitted.len() == files.len(),
            "Choose at least one file to apply and only skip reviewed files."
        );
        let mut paths = names;
        for rename in list(&run["_renames"]) {
            if paths.contains(s(&rename[1][0])) {
                paths.insert(s(&rename[0][0]));
            }
        }
        let dir = tempfile::tempdir()?;
        let cmd = || -> Result<Command> {
            let mut c = raw(&self.root)?;
            c.env("GIT_INDEX_FILE", dir.path().join("index"))
                .arg("--literal-pathspecs");
            Ok(c)
        };
        let base = s(&run["_base"]);
        output(cmd()?.args(["read-tree", s(&run["tree"])]), &[])?;
        output(
            cmd()?
                .args(["restore", "--staged", "--source", base, "--"])
                .args(paths),
            &[],
        )?;
        let tree = String::from_utf8(output(cmd()?.arg("write-tree"), &[])?)?;
        let delta = changes(&self.root, base, tree.trim())?;
        ensure!(
            delta["files"] == json!(keep),
            "These changes depend on each other. Keep related paths together."
        );
        Ok(delta)
    }
    // Only commit a complete, unchanged receipt on a clean starting tree.
    // Prepare Git's next index separately. Never stage the current working directory.
    pub fn commit(&self, run: &V, message: &str) -> Result<String> {
        let root = &self.root;
        let head = git(root, &["rev-parse", "--verify", "HEAD"])?;
        let branch = git(root, &["symbolic-ref", "-q", "HEAD"])
            .context("Choose a branch before committing.")?;
        ensure!(
            run["_branch"] == branch && run["_head"] == head,
            "The branch changed after Apply. Check Git status."
        );
        let dir = PathBuf::from(git(root, &["rev-parse", "--absolute-git-dir"])?);
        for marker in [
            "MERGE_HEAD",
            "CHERRY_PICK_HEAD",
            "REVERT_HEAD",
            "rebase-merge",
            "rebase-apply",
            "sequencer",
        ] {
            ensure!(
                !dir.join(marker).try_exists()?,
                "Finish the current Git operation first."
            );
        }
        let before = git(
            root,
            &["rev-parse", &format!("{}^{{tree}}", s(&run["_previous"]))],
        )?;
        let after = s(&run["_base"]);
        ensure!(
            git(root, &["rev-parse", &format!("{head}^{{tree}}")])? == before && after != before,
            "The starting copy differs from HEAD. Review and commit in Git."
        );
        ensure!(
            tree(root, after, false)?.0 == after,
            "The project differs from the applied changes. Review and commit in Git."
        );
        let index = dir.join("index");
        let temp = tempfile::tempdir_in(&dir)?;
        let next = temp.path().join("index");
        output(
            git_cmd(root)
                .env("GIT_INDEX_FILE", &next)
                .args(["read-tree", after]),
            &[],
        )?;
        let lock = dir.join("index.lock");
        fs::hard_link(&next, &lock).context("Git is busy. Try again after it finishes.")?;
        let result = (|| {
            git(
                root,
                &[
                    "diff",
                    "--cached",
                    "--ita-visible-in-index",
                    "--quiet",
                    &head,
                    "--",
                ],
            )
            .context("Commit or unstage your staged changes first.")?;
            ensure!(
                git(root, &["ls-files", "-v", "-z"])?
                    .split_terminator('\0')
                    .all(|line| line.starts_with("H ")),
                "Review the index in Git."
            );
            ensure!(git(root, &["symbolic-ref", "-q", "HEAD"])? == branch, STALE);
            let commit = git(
                root,
                &[
                    "commit-tree",
                    "--no-gpg-sign",
                    after,
                    "-p",
                    &head,
                    "-m",
                    message,
                ],
            )?;
            git(
                root,
                &[
                    "update-ref",
                    "-m",
                    "ArimaOps: commit applied task",
                    "HEAD",
                    &commit,
                    &head,
                ],
            )?;
            if let Err(error) = fs::rename(&lock, &index) {
                git(root, &["update-ref", "HEAD", &head, &commit])
                    .context("Commit created but index update failed. Check Git status.")?;
                return Err(error.into());
            }
            Ok(commit)
        })();
        if result.is_err() {
            let _ = fs::remove_file(lock);
        }
        result
    }
    // Prepare every destination using trusted tree blobs. Backups remain linked until the SQLite receipt commits.
    pub fn apply(
        &self,
        run: &mut V,
        reverse: bool,
        save: impl FnOnce(&mut V) -> Result<()>,
    ) -> Result<()> {
        let before = s(&run["_base"]).to_owned();
        let after = s(if reverse {
            &run["_previous"]
        } else {
            &run["tree"]
        })
        .to_owned();
        let delta = changes(&self.root, &before, &after)?;
        let old = &delta["_modes"][0];
        let new = &delta["_modes"][1];
        let renamed: HashMap<_, _> = list(&delta["_renames"])
            .iter()
            .map(|r| (s(&r[1][0]), s(&r[0][0])))
            .collect();
        let metadata = git(&self.root, &["rev-parse", "--absolute-git-dir"])?;
        let tmp = tempfile::Builder::new()
            .prefix("arima-")
            .tempdir_in(metadata)?;
        let mut perms = json!({});
        let mut originals = BTreeMap::new();
        let stage = tmp.path().join("patch");
        let backups = tmp.path().join("before");
        let blob = |tree: &str, name: &str| {
            output(
                git_cmd(&self.root).args(["cat-file", "blob", &format!("{tree}:{name}")]),
                &[],
            )
        };
        let check = |n: &str| -> Result<PathBuf> {
            let path = self.root.join(n);
            no_links(&path).with_context(|| format!("{CONFLICT} {n}"))?;
            for p in path
                .parent()
                .unwrap()
                .ancestors()
                .take_while(|x| *x != self.root)
            {
                ensure!(p.join(".git").symlink_metadata().is_err(), "{CONFLICT} {n}");
            }
            Ok(path)
        };
        let meta = |m: &fs::Metadata| {
            (
                m.dev(),
                m.ino(),
                m.mtime(),
                m.mtime_nsec(),
                m.ctime(),
                m.ctime_nsec(),
            )
        };
        for (n, exec) in pairs(old) {
            let path = check(n)?;
            let m = path
                .symlink_metadata()
                .with_context(|| format!("{CONFLICT} {n}"))?;
            ensure!(
                m.is_file() && m.nlink() == 1 && (m.mode() & 0o100 != 0) == *exec,
                "{CONFLICT} {n}"
            );
            perms[n] = json!(m.mode() & 0o777);
            originals.insert(n, meta(&m));
            let expected = blob(&before, n)?;
            let actual = fs::read(&path)?;
            if actual != expected {
                ensure!(new.get(n).is_some(), "{CONFLICT} {n}");
                let theirs = blob(&after, n)?;
                ensure!(theirs != actual, "{CONFLICT} {n}");
                fs::write(tmp.path().join("base"), expected)?;
                fs::write(tmp.path().join("theirs"), theirs)?;
                let merged = output(
                    git_cmd(tmp.path())
                        .args(["merge-file", "-p"])
                        .arg(&path)
                        .args(["base", "theirs"]),
                    &[],
                )
                .with_context(|| format!("{CONFLICT} {n}"))?;
                let dest = stage.join(n);
                fs::create_dir_all(dest.parent().unwrap())?;
                fs::write(dest, merged)?;
            }
        }
        for (n, exec) in pairs(new) {
            let p = check(n)?;
            if old.get(n).is_none() && p.symlink_metadata().is_ok() {
                ensure!(
                    p.is_dir() && pairs(old).any(|(k, _)| k.starts_with(&format!("{n}/"))),
                    "{CONFLICT} {n}"
                )
            }
            let tmpfile = stage.join(n);
            if !tmpfile.exists() {
                fs::create_dir_all(tmpfile.parent().unwrap())?;
                fs::write(&tmpfile, blob(&after, n)?)?
            }
            let source = renamed.get(n.as_str()).copied().unwrap_or(n);
            let mut mode = perms[source]
                .as_u64()
                .or_else(|| run["_permissions"][n].as_u64())
                .unwrap_or((tmpfile.metadata()?.mode() & 0o777) as u64)
                as u32;
            if (mode & 0o100 != 0) != *exec {
                if *exec == true {
                    mode |= (mode & 0o444) >> 2
                } else {
                    mode &= !0o111
                }
            }
            fs::set_permissions(tmpfile, fs::Permissions::from_mode(mode))?;
        }
        for (n, m) in originals {
            let path = check(n)?;
            ensure!(meta(&path.symlink_metadata()?) == m, "{CONFLICT} {n}");
            let backup = backups.join(n);
            fs::create_dir_all(backup.parent().unwrap())?;
            fs::hard_link(path, backup)?;
        }
        enum Undo {
            Restore(PathBuf, PathBuf),
            Delete(PathBuf),
            Mkdir(PathBuf, u32),
            Rmdir(PathBuf),
        }
        let mut actions = vec![];
        git(
            &self.root,
            &["update-ref", &self.reference, &after, &before],
        )?;
        let result = (|| {
            let mut remove = BTreeSet::new();
            for (n, _) in pairs(old).filter(|(n, _)| new.get(n.as_str()).is_none()) {
                let path = check(n)?;
                fs::remove_file(&path)?;
                actions.push(Undo::Restore(backups.join(n), path));
                let mut parents = vec![];
                for p in Path::new(n).ancestors().skip(1) {
                    parents.push(self.root.join(p));
                    if new.get(p.to_string_lossy().as_ref()).is_some() {
                        remove.extend(parents);
                        break;
                    }
                }
            }
            for p in remove.into_iter().rev() {
                let mode = p.metadata()?.mode() & 0o777;
                fs::remove_dir(&p)?;
                actions.push(Undo::Mkdir(p, mode))
            }
            for (n, _) in pairs(new) {
                let path = check(n)?;
                if old.get(n).is_some() {
                    fs::rename(stage.join(n), &path)?;
                    actions.push(Undo::Restore(backups.join(n), path))
                } else {
                    for p in path
                        .parent()
                        .unwrap()
                        .ancestors()
                        .take_while(|p| !p.exists())
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                    {
                        fs::create_dir(p)?;
                        actions.push(Undo::Rmdir(p.to_owned()))
                    }
                    fs::hard_link(stage.join(n), &path)?;
                    actions.push(Undo::Delete(path))
                }
            }
            if !reverse {
                run["_permissions"] = perms;
                run["_branch"] = json!(git(&self.root, &["symbolic-ref", "-q", "HEAD"]).ok());
                run["_head"] = json!(git(&self.root, &["rev-parse", "--verify", "HEAD"]).ok());
                run["canCommit"] = json!(run["_branch"].is_string() && run["_head"].is_string());
            }
            save(run)
        })();
        if let Err(e) = result {
            let mut failed = false;
            for action in actions.into_iter().rev() {
                failed |= match action {
                    Undo::Restore(a, b) => fs::rename(a, b),
                    Undo::Delete(p) => fs::remove_file(p),
                    Undo::Rmdir(p) => fs::remove_dir(p),
                    Undo::Mkdir(p, m) => fs::create_dir(&p)
                        .and_then(|_| fs::set_permissions(p, fs::Permissions::from_mode(m))),
                }
                .is_err()
            }
            if git(
                &self.root,
                &["update-ref", &self.reference, &before, &after],
            )
            .is_err()
                || failed
            {
                bail!(
                    "Rollback incomplete. Originals kept in {}",
                    tmp.keep().display()
                )
            }
            return Err(e);
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Result<(tempfile::TempDir, Copy)> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("project");
        fs::create_dir(&root)?;
        initialize(&root, true)?;
        let c = Copy::new(dir.path(), root, "abc")?;
        Ok((dir, c))
    }
    #[test]
    fn commit_only_an_unchanged_receipt() -> Result<()> {
        let (_d, c) = fixture()?;
        git(&c.root, &["config", "user.name", "Test"])?;
        git(&c.root, &["config", "user.email", "test@example.org"])?;
        let base = c.create()?;
        fs::write(c.path.join("change"), "reviewed")?;
        let mut run = c.result(&base)?;
        run["_base"] = json!(base);
        c.apply(&mut run, false, |r| {
            r["_previous"] = r["_base"].take();
            r["_base"] = r["tree"].clone();
            Ok(())
        })?;
        let head = git(&c.root, &["rev-parse", "HEAD"])?;
        fs::write(c.root.join("change"), "edited")?;
        assert!(c.commit(&run, "wrong").is_err());
        fs::write(c.root.join("change"), "reviewed")?;
        git(&c.root, &["add", "change"])?;
        assert!(c.commit(&run, "staged").is_err());
        assert_eq!(git(&c.root, &["rev-parse", "HEAD"])?, head);
        assert_eq!(
            git(&c.root, &["diff", "--cached", "--name-only"])?,
            "change"
        );
        git(&c.root, &["restore", "--staged", "change"])?;
        let commit = c.commit(&run, "reviewed")?;
        assert_eq!(git(&c.root, &["rev-parse", "HEAD"])?, commit);
        assert_eq!(git(&c.root, &["status", "--porcelain"])?, "");
        assert!(c.commit(&run, "repeat").is_err());
        Ok(())
    }
    #[test]
    fn private_snapshot() -> Result<()> {
        let (_d, c) = fixture()?;
        fs::write(c.root.join(".env"), "private")?;
        fs::write(c.root.join(".env.example"), "KEY=")?;
        fs::write(c.root.join("a"), "orig\r\n")?;
        fs::write(c.root.join(".gitattributes"), "a filter=test text eol=lf\n")?;
        git(&c.root, &["config", "filter.test.clean", "tr a-z A-Z"])?;
        git(&c.root, &["add", "-f", ".env"])?;
        output(
            author(&mut git_cmd(&c.root)).args(["commit", "-qm", "test"]),
            &[],
        )?;
        let head = git(&c.root, &["rev-parse", "HEAD"])?;
        let b = c.create()?;
        assert!(!c.path.join(".env").exists());
        assert!(c.path.join(".env.example").exists());
        assert_eq!(fs::read(c.path.join("a"))?, b"orig\r\n");
        fs::write(c.path.join(".env"), "other")?;
        fs::write(c.path.join("a"), "new\r\n")?;
        fs::write(c.path.join("binary"), b"\x00x")?;
        let mut r = c.result(&b)?;
        assert_eq!(r["leftOut"], json!([".env"]));
        r["_base"] = json!(b);
        c.apply(&mut r, false, |_| Ok(()))?;
        assert_eq!(fs::read(c.root.join("a"))?, b"new\r\n");
        assert_eq!(fs::read(c.root.join(".env"))?, b"private");
        r["_previous"] = json!(b);
        r["_base"] = r["tree"].clone();
        c.apply(&mut r, true, |_| Ok(()))?;
        assert!(!c.root.join("binary").exists());
        assert_eq!(git(&c.root, &["rev-parse", "HEAD"])?, head);
        assert_eq!(git(&c.root, &["diff", "--cached"])?, "");
        c.remove()
    }
    #[test]
    fn conflicts_and_rollback() -> Result<()> {
        let (_d, c) = fixture()?;
        let a = c.root.join("a");
        fs::write(&a, "one\ntwo\nthree\nfour\n")?;
        let b = c.create()?;
        fs::write(c.path.join("a"), "one\ntwo\nthree\nedit\n")?;
        fs::write(c.path.join("new"), "new")?;
        let mut r = c.result(&b)?;
        r["_base"] = json!(b);
        fs::write(&a, "one\ntwo\nthree\nmine\n")?;
        assert!(c.apply(&mut r, false, |_| Ok(())).is_err());
        assert!(!c.root.join("new").exists());
        fs::write(&a, "mine\ntwo\nthree\nfour\n")?;
        assert!(c.apply(&mut r, false, |_| bail!("database")).is_err());
        assert_eq!(fs::read_to_string(&a)?, "mine\ntwo\nthree\nfour\n");
        assert!(!c.root.join("new").exists());
        c.apply(&mut r, false, |_| Ok(()))?;
        assert_eq!(fs::read_to_string(a)?, "mine\ntwo\nthree\nedit\n");
        Ok(())
    }
    #[test]
    fn replace_file_with_directory_and_undo() -> Result<()> {
        let (_d, c) = fixture()?;
        fs::write(c.root.join("a"), b"\0raw")?;
        fs::set_permissions(c.root.join("a"), fs::Permissions::from_mode(0o750))?;
        let base = c.create()?;
        fs::rename(c.path.join("a"), c.path.join("moved"))?;
        fs::create_dir(c.path.join("a"))?;
        fs::write(c.path.join("a/empty"), "")?;
        let mut r = c.result(&base)?;
        r["_base"] = json!(base);
        fs::write(c.root.join("moved"), "existing")?;
        assert!(c.apply(&mut r, false, |_| Ok(())).is_err());
        fs::remove_file(c.root.join("moved"))?;
        c.apply(&mut r, false, |_| Ok(()))?;
        assert!(c.root.join("a/empty").is_file());
        assert_eq!(c.root.join("moved").metadata()?.mode() & 0o777, 0o750);
        r["_previous"] = json!(base);
        r["_base"] = r["tree"].clone();
        fs::write(c.root.join("a/user"), "keep")?;
        assert!(c.apply(&mut r, true, |_| Ok(())).is_err());
        assert!(c.root.join("a/empty").is_file());
        fs::remove_file(c.root.join("a/user"))?;
        c.apply(&mut r, true, |_| Ok(()))?;
        assert_eq!(fs::read(c.root.join("a"))?, b"\0raw");
        Ok(())
    }
    #[test]
    fn working_bytes_while_index_and_stash_differ() -> Result<()> {
        let (_d, c) = fixture()?;
        let path = c.root.join("tool");
        fs::write(&path, "committed")?;
        fs::create_dir_all(c.root.join("node_modules"))?;
        fs::write(c.root.join("node_modules/dep"), "ignored")?;
        fs::create_dir_all(c.root.join(".aws"))?;
        fs::write(c.root.join(".aws/.env.example"), "protected")?;
        git(
            &c.root,
            &[
                "add",
                "-f",
                "--",
                "tool",
                "node_modules/dep",
                ".aws/.env.example",
            ],
        )?;
        output(
            author(&mut git_cmd(&c.root)).args(["commit", "-qm", "base"]),
            &[],
        )?;
        fs::write(&path, "stashed")?;
        output(
            author(&mut git_cmd(&c.root)).args(["stash", "push", "-q"]),
            &[],
        )?;
        fs::write(&path, "staged")?;
        git(&c.root, &["add", "tool"])?;
        fs::write(&path, "working")?;
        git(&c.root, &["config", "core.fileMode", "false"])?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
        let index = fs::read(c.root.join(".git/index"))?;
        let stash = git(&c.root, &["rev-parse", "refs/stash"])?;
        let base = c.create()?;
        assert!(!c.path.join("node_modules").exists());
        assert!(!c.path.join(".aws").exists());
        assert_eq!(fs::read(c.path.join("tool"))?, b"working");
        fs::write(c.path.join("tool"), "changed")?;
        fs::write(c.path.join(".env"), "ignored")?;
        let mut change = c.result(&base)?;
        assert_eq!(change["leftOut"], json!([".env"]));
        change["_base"] = json!(base);
        c.apply(&mut change, false, |_| Ok(()))?;
        assert_eq!(fs::read(&path)?, b"changed");
        assert_eq!(path.metadata()?.mode() & 0o777, 0o700);
        assert_eq!(git(&c.root, &["rev-parse", "refs/stash"])?, stash);
        assert_eq!(fs::read(c.root.join(".git/index"))?, index);
        assert!(!c.root.join(".env").exists());
        Ok(())
    }
    #[test]
    fn nested_repository_refused() -> Result<()> {
        let (_d, c) = fixture()?;
        let base = c.create()?;
        let inner = c.path.join("inner");
        fs::create_dir(&inner)?;
        initialize(&inner, true)?;
        assert!(c.result(&base).is_err());
        Ok(())
    }
    #[test]
    fn ignored_links_do_not_fail_the_copy() -> Result<()> {
        let (_d, c) = fixture()?;
        let b = c.create()?;
        fs::write(c.path.join(".gitignore"), ".venv/\n")?;
        fs::create_dir_all(c.path.join(".venv/bin"))?;
        std::os::unix::fs::symlink("/usr/bin/python3", c.path.join(".venv/bin/python3"))?;
        c.links()?;
        assert!(c.result(&b).is_ok());
        std::os::unix::fs::symlink("/usr/bin/python3", c.path.join("python3"))?;
        assert!(c.links().is_err());
        Ok(())
    }
    #[test]
    fn links() -> Result<()> {
        let (_d, c) = fixture()?;
        let b = c.create()?;
        std::os::unix::fs::symlink(&c.root, c.path.join("escape"))?;
        assert!(c.links().is_err());
        assert!(c.result(&b).is_err());
        Ok(())
    }
}
