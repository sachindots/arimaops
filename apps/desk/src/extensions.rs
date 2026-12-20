//! Auto-discovery and persistence for local Skills, Plugins, MCP servers, and Dot's avatar.
//! Reads only structural metadata (command, args, url, transport, SKILL.md); never reads
//! credential files, env maps, or auth headers.
use crate::common::*;
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AvatarSettings {
    pub pace: f64,
    pub colour: String,
    pub corner: String,
    pub size: String,
    pub words: bool,
    pub voice: String,
    pub brain: String,
    pub keep: bool,
}

impl Default for AvatarSettings {
    fn default() -> Self {
        Self {
            pace: 1.0,
            colour: "ice".into(),
            corner: "br".into(),
            size: "medium".into(),
            words: false,
            voice: "Kore".into(),
            brain: "gemini".into(),
            keep: false,
        }
    }
}

fn avatar_path() -> PathBuf {
    if let Some(p) = env::var_os("ARIMA_AVATAR_SETTINGS").filter(|s| !s.is_empty()) {
        return PathBuf::from(p);
    }
    home().join(".config/d/settings.json")
}

pub fn load_avatar() -> V {
    let settings = load_avatar_from(&avatar_path());
    serde_json::to_value(settings).unwrap_or_else(|_| json!({}))
}

fn load_avatar_from(path: &Path) -> AvatarSettings {
    let mut s = AvatarSettings::default();
    if let Some(V::Object(map)) = fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
    {
        for (k, v) in map {
            apply_avatar_field(&mut s, &k, &v);
        }
    }
    s
}

fn apply_avatar_field(s: &mut AvatarSettings, key: &str, v: &V) -> bool {
    match key {
        "pace" => {
            if let Some(n) = v.as_f64() {
                s.pace = n.clamp(0.7, 1.6);
                return true;
            }
        }
        "colour" => {
            if let Some(val) = v.as_str() {
                if matches!(val, "ice" | "film" | "mint" | "gold") {
                    s.colour = val.into();
                    return true;
                }
            }
        }
        "corner" => {
            if let Some(val) = v.as_str() {
                if matches!(val, "tl" | "tr" | "bl" | "br") {
                    s.corner = val.into();
                    return true;
                }
            }
        }
        "size" => {
            if let Some(val) = v.as_str() {
                if matches!(val, "small" | "medium" | "large") {
                    s.size = val.into();
                    return true;
                }
            }
        }
        "voice" => {
            if let Some(val) = v.as_str() {
                if matches!(val, "Kore" | "Aoede" | "Leda" | "Sulafat") {
                    s.voice = val.into();
                    return true;
                }
            }
        }
        "words" => {
            if let Some(b) = v.as_bool() {
                s.words = b;
                return true;
            }
        }
        "keep" => {
            if let Some(b) = v.as_bool() {
                s.keep = b;
                return true;
            }
        }
        _ => {}
    }
    false
}

fn write_atomic_private(path: &Path, value: &V) -> Result<()> {
    let dir = path.parent().context("Settings path needs a parent.")?;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let mut tmp = NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(tmp.as_file_mut(), value)?;
    tmp.as_file()
        .set_permissions(fs::Permissions::from_mode(0o600))?;
    tmp.persist(path)?;
    Ok(())
}

pub fn update_avatar(patch: &V) -> Result<V> {
    let path = avatar_path();
    let mut s = load_avatar_from(&path);
    if let Some(map) = patch.as_object() {
        for (k, v) in map {
            apply_avatar_field(&mut s, k, v);
        }
    }
    let val = serde_json::to_value(&s)?;
    write_atomic_private(&path, &val)?;
    Ok(val)
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct ExtensionsConfig {
    disabled_skills: Vec<String>,
    enabled_mcp: Vec<String>,
    custom_skills: Vec<CustomSkill>,
    custom_mcp: Vec<CustomMcp>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
struct CustomSkill {
    name: String,
    description: String,
    text: String,
    enabled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
struct CustomMcp {
    name: String,
    transport: String,
    target: String,
    args: Vec<String>,
    enabled: bool,
}

fn extensions_path() -> PathBuf {
    if let Some(p) = env::var_os("ARIMA_EXTENSIONS_FILE").filter(|s| !s.is_empty()) {
        return PathBuf::from(p);
    }
    home().join(".config/d/extensions.json")
}

fn load_ext_cfg(path: &Path) -> ExtensionsConfig {
    fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn parse_skill_frontmatter(raw: &str, fallback: &str) -> (String, String) {
    let trimmed = raw.trim_start();
    if let Some(rest) = trimmed.strip_prefix("---") {
        if let Some((front, _)) = rest.split_once("\n---") {
            let mut name = fallback.to_owned();
            let mut desc = String::new();
            for line in front.lines() {
                let line = line.trim();
                if let Some(v) = line.strip_prefix("name:") {
                    let v = v.trim().trim_matches('"').trim_matches('\'');
                    if !v.is_empty() {
                        name = v.to_owned();
                    }
                } else if let Some(v) = line.strip_prefix("description:") {
                    desc = v.trim().trim_matches('"').trim_matches('\'').to_owned();
                }
            }
            return (name, desc);
        }
    }
    (fallback.to_owned(), String::new())
}

fn scan_skills(dir: &Path, source: &str, disabled: &HashSet<String>, out: &mut Vec<V>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut dirs: Vec<_> = entries
        .filter_map(std::result::Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    for entry in dirs {
        let file = entry.join("SKILL.md");
        if !file.is_file() {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&file) else {
            continue;
        };
        let folder = entry
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (name, desc) = parse_skill_frontmatter(&raw, &folder);
        let id = format!("{source}:{folder}");
        let enabled = !disabled.contains(&id) && !disabled.contains(&name);
        out.push(json!({
            "id": id,
            "name": name,
            "description": limit(&desc, 200),
            "source": source,
            "enabled": enabled,
            "custom": false
        }));
    }
}

fn scan_plugins(
    dir: &Path,
    source: &str,
    disabled: &HashSet<String>,
    skills_out: &mut Vec<V>,
    plugins_out: &mut Vec<V>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut dirs: Vec<_> = entries
        .filter_map(std::result::Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    for plugin in dirs {
        let name = plugin
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let skills_dir = plugin.join("skills");
        let before = skills_out.len();
        scan_skills(
            &skills_dir,
            &format!("{source}/{name}"),
            disabled,
            skills_out,
        );
        plugins_out.push(json!({
            "id": format!("{source}:{name}"),
            "name": name,
            "source": source,
            "skills": skills_out.len() - before
        }));
    }
}

fn read_json_mcp(path: &Path, source: &str, enabled_set: &HashSet<String>, out: &mut Vec<V>) {
    let Ok(bytes) = fs::read(path) else {
        return;
    };
    let Ok(v) = serde_json::from_slice::<V>(&bytes) else {
        return;
    };
    let Some(map) = v["mcpServers"].as_object() else {
        return;
    };
    for (name, entry) in map {
        let Some(obj) = entry.as_object() else {
            continue;
        };
        let url = obj.get("url").and_then(V::as_str).unwrap_or("").trim();
        let command = obj.get("command").and_then(V::as_str).unwrap_or("").trim();
        let (transport, target, args) = if !url.is_empty() && url.starts_with("https://") {
            ("https", url.to_owned(), Vec::<String>::new())
        } else if !command.is_empty() {
            let args = obj
                .get("args")
                .and_then(V::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(V::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            ("stdio", command.to_owned(), args)
        } else {
            continue;
        };
        let id = format!("{source}:{name}");
        let enabled = enabled_set.contains(&id) || enabled_set.contains(name);
        out.push(json!({
            "id": id,
            "name": name,
            "source": source,
            "transport": transport,
            "target": limit(&target, 200),
            "args": args,
            "enabled": enabled,
            "custom": false
        }));
    }
}

fn parse_toml_array(raw: &str) -> Vec<String> {
    let inner = raw.trim().trim_start_matches('[').trim_end_matches(']');
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut esc = false;
    for ch in inner.chars() {
        if esc {
            cur.push(ch);
            esc = false;
            continue;
        }
        match (quote, ch) {
            (Some(_), '\\') => esc = true,
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '"' | '\'') => quote = Some(ch),
            (None, ',') if !cur.is_empty() => {
                out.push(std::mem::take(&mut cur));
            }
            _ => {}
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn read_codex_mcp(path: &Path, enabled_set: &HashSet<String>, out: &mut Vec<V>) {
    let Ok(raw) = fs::read_to_string(path) else {
        return;
    };
    let mut current: Option<String> = None;
    let mut command = String::new();
    let mut url = String::new();
    let mut args = Vec::<String>::new();

    let flush = |name: &mut Option<String>,
                 command: &mut String,
                 url: &mut String,
                 args: &mut Vec<String>,
                 out: &mut Vec<V>| {
        if let Some(n) = name.take() {
            let (transport, target, a) = if !url.is_empty() && url.starts_with("https://") {
                ("https", url.clone(), Vec::new())
            } else if !command.is_empty() {
                ("stdio", command.clone(), args.clone())
            } else {
                command.clear();
                url.clear();
                args.clear();
                return;
            };
            let id = format!("codex:{n}");
            let enabled = enabled_set.contains(&id) || enabled_set.contains(&n);
            out.push(json!({
                "id": id,
                "name": n,
                "source": "codex",
                "transport": transport,
                "target": limit(&target, 200),
                "args": a,
                "enabled": enabled,
                "custom": false
            }));
        }
        command.clear();
        url.clear();
        args.clear();
    };

    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if t.starts_with('[') && t.ends_with(']') {
            flush(&mut current, &mut command, &mut url, &mut args, out);
            let sec = t.trim_start_matches('[').trim_end_matches(']').trim();
            if let Some(name) = sec.strip_prefix("mcp_servers.") {
                if !name.contains('.') {
                    let clean = name.trim_matches('"').trim_matches('\'');
                    if !clean.is_empty() {
                        current = Some(clean.to_owned());
                    }
                }
            }
            continue;
        }
        if current.is_some() {
            if let Some((k, v)) = t.split_once('=') {
                match k.trim() {
                    "command" => command = v.trim().trim_matches('"').trim_matches('\'').to_owned(),
                    "url" => url = v.trim().trim_matches('"').trim_matches('\'').to_owned(),
                    "args" => args = parse_toml_array(v),
                    _ => {}
                }
            }
        }
    }
    flush(&mut current, &mut command, &mut url, &mut args, out);
}

pub fn snapshot() -> V {
    snapshot_from(&home(), &extensions_path())
}

fn snapshot_from(base_home: &Path, cfg_path: &Path) -> V {
    let cfg = load_ext_cfg(cfg_path);
    let disabled: HashSet<String> = cfg.disabled_skills.iter().cloned().collect();
    let enabled_mcp: HashSet<String> = cfg.enabled_mcp.iter().cloned().collect();
    let mut skills = Vec::new();
    let mut plugins = Vec::new();
    let mut mcp = Vec::new();

    scan_skills(
        &base_home.join(".agents/skills"),
        "agents",
        &disabled,
        &mut skills,
    );
    scan_skills(
        &base_home.join(".claude/skills"),
        "claude",
        &disabled,
        &mut skills,
    );
    scan_skills(
        &base_home.join(".codex/skills"),
        "codex",
        &disabled,
        &mut skills,
    );
    scan_plugins(
        &base_home.join(".gemini/config/plugins"),
        "gemini-plugin",
        &disabled,
        &mut skills,
        &mut plugins,
    );
    scan_plugins(
        &base_home.join(".claude/plugins"),
        "claude-plugin",
        &disabled,
        &mut skills,
        &mut plugins,
    );
    scan_plugins(
        &base_home.join(".codex/plugins"),
        "codex-plugin",
        &disabled,
        &mut skills,
        &mut plugins,
    );
    for c in &cfg.custom_skills {
        skills.push(json!({
            "id": format!("custom:{}", c.name),
            "name": c.name,
            "description": c.description,
            "text": c.text,
            "source": "custom",
            "enabled": c.enabled,
            "custom": true
        }));
    }

    read_json_mcp(
        &base_home.join(".gemini/config/mcp_config.json"),
        "gemini",
        &enabled_mcp,
        &mut mcp,
    );
    read_json_mcp(
        &base_home.join(".claude/settings.json"),
        "claude",
        &enabled_mcp,
        &mut mcp,
    );
    read_json_mcp(
        &base_home.join(".claude/.claude.json"),
        "claude-app",
        &enabled_mcp,
        &mut mcp,
    );
    read_codex_mcp(
        &base_home.join(".codex/config.toml"),
        &enabled_mcp,
        &mut mcp,
    );
    for m in &cfg.custom_mcp {
        mcp.push(json!({
            "id": format!("custom:{}", m.name),
            "name": m.name,
            "source": "custom",
            "transport": m.transport,
            "target": m.target,
            "args": m.args,
            "enabled": m.enabled,
            "custom": true
        }));
    }

    json!({
        "skills": skills,
        "plugins": plugins,
        "mcp": mcp,
    })
}

pub fn handle(q: &V) -> Result<V> {
    let cfg_path = extensions_path();
    let mut cfg = load_ext_cfg(&cfg_path);
    match s(&q["op"]) {
        "scan" => return Ok(snapshot()),
        "toggle_skill" => {
            let id = s(&q["id"]).trim();
            let enabled = q["enabled"] == true;
            if let Some(name) = id.strip_prefix("custom:") {
                if let Some(item) = cfg.custom_skills.iter_mut().find(|c| c.name == name) {
                    item.enabled = enabled;
                }
            } else if enabled {
                cfg.disabled_skills.retain(|x| x != id);
            } else if !id.is_empty() && !cfg.disabled_skills.iter().any(|x| x == id) {
                cfg.disabled_skills.push(id.to_owned());
            }
        }
        "toggle_mcp" => {
            let id = s(&q["id"]).trim();
            let enabled = q["enabled"] == true;
            if let Some(name) = id.strip_prefix("custom:") {
                if let Some(item) = cfg.custom_mcp.iter_mut().find(|m| m.name == name) {
                    item.enabled = enabled;
                }
            } else if enabled {
                if !id.is_empty() && !cfg.enabled_mcp.iter().any(|x| x == id) {
                    cfg.enabled_mcp.push(id.to_owned());
                }
            } else {
                cfg.enabled_mcp.retain(|x| x != id);
            }
        }
        "add_skill" => {
            let name = s(&q["name"]).trim().to_owned();
            let description = s(&q["description"]).trim().to_owned();
            let text = s(&q["text"]).trim().to_owned();
            ensure!(!name.is_empty() && name.len() <= 64, "Enter a skill name.");
            ensure!(
                !text.is_empty() && text.len() <= 4000,
                "Enter skill instructions."
            );
            cfg.custom_skills.retain(|c| c.name != name);
            cfg.custom_skills.push(CustomSkill {
                name,
                description: limit(&description, 200),
                text,
                enabled: true,
            });
        }
        "remove_skill" => {
            let name = s(&q["name"]).trim();
            cfg.custom_skills.retain(|c| c.name != name);
        }
        "add_mcp" => {
            let name = s(&q["name"]).trim().to_owned();
            let transport = s(&q["transport"]).trim().to_owned();
            let target = s(&q["target"]).trim().to_owned();
            ensure!(
                !name.is_empty() && name.len() <= 60,
                "Enter an MCP server name."
            );
            ensure!(
                matches!(transport.as_str(), "stdio" | "https"),
                "Choose stdio or https."
            );
            ensure!(
                !target.is_empty() && target.len() <= 2048,
                "Enter a command or HTTPS URL."
            );
            if transport == "https" {
                ensure!(target.starts_with("https://"), "Use an https:// URL.");
            }
            let args: Vec<String> = q["args"]
                .as_array()
                .map(|a| a.iter().filter_map(V::as_str).map(str::to_owned).collect())
                .unwrap_or_default();
            cfg.custom_mcp.retain(|m| m.name != name);
            cfg.custom_mcp.push(CustomMcp {
                name,
                transport,
                target,
                args,
                enabled: true,
            });
        }
        "remove_mcp" => {
            let name = s(&q["name"]).trim();
            cfg.custom_mcp.retain(|m| m.name != name);
        }
        _ => bail!("Unknown extensions operation."),
    }
    write_atomic_private(&cfg_path, &serde_json::to_value(&cfg)?)?;
    Ok(snapshot())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovers_skills_plugins_and_strips_mcp_secrets() {
        let dir = tempfile::tempdir().unwrap();
        let cfg_path = dir.path().join("cfg/extensions.json");
        let sdir = dir.path().join(".agents/skills/demo");
        fs::create_dir_all(&sdir).unwrap();
        fs::write(
            sdir.join("SKILL.md"),
            "---\nname: Demo\ndescription: Test skill\n---\nInstructions.",
        )
        .unwrap();
        let pdir = dir.path().join(".gemini/config/plugins/myplug/skills/sub");
        fs::create_dir_all(&pdir).unwrap();
        fs::write(pdir.join("SKILL.md"), "---\nname: Sub\n---\nBody.").unwrap();
        let mdir = dir.path().join(".gemini/config");
        fs::create_dir_all(&mdir).unwrap();
        fs::write(
            mdir.join("mcp_config.json"),
            r#"{"mcpServers":{"s1":{"command":"/usr/bin/echo","args":["a"],"env":{"SECRET":"xyz"}}}}"#,
        )
        .unwrap();
        let snap = snapshot_from(dir.path(), &cfg_path);
        assert_eq!(snap["skills"].as_array().unwrap().len(), 2);
        assert_eq!(snap["plugins"].as_array().unwrap().len(), 1);
        assert_eq!(snap["mcp"].as_array().unwrap().len(), 1);
        let raw = snap.to_string();
        assert!(!raw.contains("SECRET") && !raw.contains("xyz"));
    }

    #[test]
    fn avatar_settings_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("d/settings.json");
        let mut s = load_avatar_from(&path);
        assert!(apply_avatar_field(&mut s, "corner", &json!("tl")));
        assert!(apply_avatar_field(&mut s, "voice", &json!("Aoede")));
        assert!(!apply_avatar_field(&mut s, "corner", &json!("invalid")));
        write_atomic_private(&path, &serde_json::to_value(&s).unwrap()).unwrap();
        let loaded = load_avatar_from(&path);
        assert_eq!(loaded.corner, "tl");
        assert_eq!(loaded.voice, "Aoede");
    }
}
