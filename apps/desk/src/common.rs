pub use anyhow::{anyhow, bail, ensure, Context, Result};
pub use rusqlite::{params, Connection, OptionalExtension};
pub use serde_json::{json, Value as V};
use sha2::{Digest, Sha256};
pub use std::{
    collections::{BTreeMap, HashMap, HashSet},
    env, fs,
    io::{Read, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
pub type Env = HashMap<String, String>;
pub type Stop = Arc<AtomicBool>;
pub fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
pub fn token() -> String {
    format!("{:024x}", rand::random::<u128>() >> 32)
}
pub fn hash(data: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(data))
}
pub fn s(v: &V) -> &str {
    v.as_str().unwrap_or_default()
}
pub fn list(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}
pub fn pairs(v: &V) -> impl Iterator<Item = (&String, &V)> {
    v.as_object().into_iter().flatten()
}
pub fn merge(v: &mut V, other: V) {
    for (k, x) in pairs(&other) {
        v[k] = x.clone()
    }
}
pub fn valid(k: &str) -> Result<&str> {
    ensure!(
        (1..=72).contains(&k.len())
            && k.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c)),
        "Invalid workspace key."
    );
    Ok(k)
}
pub fn private(path: &Path) -> Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)?;
    let m = path.symlink_metadata()?;
    ensure!(
        m.is_dir() && m.uid() == unsafe { libc::getuid() },
        "Unsafe directory."
    );
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}
pub fn database(path: &Path) -> Result<Connection> {
    let f = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)?;
    ensure!(f.metadata()?.nlink() == 1, "Unsafe database.");
    f.set_permissions(fs::Permissions::from_mode(0o600))?;
    Ok(Connection::open(path)?)
}
pub fn home() -> PathBuf {
    PathBuf::from(env::var_os("HOME").expect("HOME"))
}
pub fn limit(t: &str, n: usize) -> String {
    t.chars().take(n).collect()
}
pub fn utf8(data: &[u8]) -> String {
    String::from_utf8_lossy(data).into_owned()
}
pub type Emit = Arc<dyn Fn(V) + Send + Sync>;
