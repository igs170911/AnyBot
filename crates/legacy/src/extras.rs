//! Skills, pages, connectors, vault and what is only exported or left behind.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::model::{OldMcp, OldOther, OldPage, OldSkill, OldVaultItem, Secret, Skipped};
use crate::seal::{LOCKED, OldKey, VAULT_AAD, open_bytes};
use crate::state::State;

/// The old built-in skills: the new version brings its own.
const BUILTIN: [&str; 8] = [
    "pdf",
    "xlsx",
    "docx",
    "pptx",
    "web-design",
    "deep-research",
    "browser-automation",
    "skill-creator",
];
/// A skill folder bigger than this is not read (the old install limit was 6 MB).
const SKILL_MAX: u64 = 8 * 1024 * 1024;
/// Values that are secrets in an export, by their key.
const SECRET_KEYS: [&str; 6] = [
    "api_key",
    "token",
    "password",
    "key",
    "client_secret",
    "link_key",
];

/// The old folder name of a skill (`slug_of`).
fn slug_of(name: &str) -> String {
    let mut o: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    while o.contains("--") {
        o = o.replace("--", "-");
    }
    let o: String = o
        .trim_matches(|c| c == '-' || c == '.')
        .chars()
        .take(48)
        .collect();
    if o.is_empty() { "skill".into() } else { o }
}

fn files_under(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>, total: &mut u64) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        let Ok(meta) = std::fs::symlink_metadata(&p) else {
            continue;
        };
        if meta.is_dir() {
            files_under(root, &p, out, total);
        } else if meta.is_file() {
            *total += meta.len();
            if *total > SKILL_MAX {
                return;
            }
            let rel = p
                .strip_prefix(root)
                .map(|r| r.to_string_lossy().replace('\\', "/"));
            if let (Ok(rel), Ok(bytes)) = (rel, std::fs::read(&p)) {
                out.push((rel, bytes));
            }
        }
    }
}

/// The skills of the person's: listed in `state.json` or lying in `skills/`, not built in.
pub fn skills(folder: &Path, state: &State) -> Vec<OldSkill> {
    let mut out: Vec<OldSkill> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for s in &state.skills {
        let slug = slug_of(&s.name);
        if s.source.starts_with("builtin:") || BUILTIN.contains(&slug.as_str()) {
            seen.push(slug);
            continue;
        }
        let dir = folder.join("skills").join(&slug);
        let mut files = Vec::new();
        files_under(&dir, &dir, &mut files, &mut 0);
        if !files.iter().any(|(p, _)| p == "SKILL.md") {
            let md = format!(
                "---\nname: {}\ndescription: {}\n---\n{}\n",
                slug,
                s.description.replace('\n', " "),
                s.instructions
            );
            files.insert(0, ("SKILL.md".into(), md.into_bytes()));
        }
        seen.push(slug);
        out.push(OldSkill {
            name: s.name.clone(),
            files,
        });
    }
    for e in std::fs::read_dir(folder.join("skills"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = e.file_name().to_string_lossy().into_owned();
        let dir = e.path();
        if !dir.join("SKILL.md").is_file()
            || seen.contains(&name)
            || BUILTIN.contains(&name.as_str())
        {
            continue;
        }
        let mut files = Vec::new();
        files_under(&dir, &dir, &mut files, &mut 0);
        out.push(OldSkill { name, files });
    }
    for s in &mut out {
        s.files.sort_by_key(|(p, _)| (p != "SKILL.md", p.clone()));
    }
    out
}

/// The pages, with their earlier versions.
pub fn pages(state: &State) -> Vec<OldPage> {
    state
        .pages
        .iter()
        .map(|p| OldPage {
            id: p.id,
            bot: p.bot,
            title: p.title.clone(),
            body: p.body.clone(),
            created_ms: p.created,
            updated_ms: p.updated,
            history: p
                .history
                .iter()
                .map(|v| (v.revision, v.at, v.body.clone()))
                .collect(),
        })
        .collect()
}

/// Take the secret values out of `map[field]` (every value of `env` and `headers`).
fn take_all(o: &mut Map<String, Value>, field: &str, out: &mut Vec<(String, Secret)>) {
    let Some(Value::Object(m)) = o.get_mut(field) else {
        return;
    };
    for (k, v) in m.iter_mut() {
        if let Value::String(s) = v
            && !s.is_empty()
        {
            let path = format!("{field}.{k}");
            if s != LOCKED {
                out.push((path.clone(), Secret::new(std::mem::take(s))));
            }
            *v = json!({ "secret": path });
        }
    }
}

/// The MCP connectors, their secrets set apart.
pub fn mcp(state: &State) -> Vec<OldMcp> {
    state
        .mcp_servers
        .iter()
        .filter_map(|s| {
            let mut config = s.as_object()?.clone();
            let name = config.get("name").and_then(Value::as_str)?.to_owned();
            let mut secrets = Vec::new();
            take_all(&mut config, "env", &mut secrets);
            take_all(&mut config, "headers", &mut secrets);
            if let Some(Value::String(p)) = config.get_mut("password")
                && !p.is_empty()
            {
                if p != LOCKED {
                    secrets.push(("password".into(), Secret::new(std::mem::take(p))));
                }
                config.insert("password".into(), json!({ "secret": "password" }));
            }
            Some(OldMcp {
                name,
                config: Value::Object(config),
                secrets,
            })
        })
        .collect()
}

/// Blank out every value kept under a secret's name.
fn strip(v: &mut Value) {
    match v {
        Value::Object(o) => {
            for (k, x) in o.iter_mut() {
                if SECRET_KEYS.contains(&k.as_str()) || k == "env" || k == "headers" {
                    *x = Value::Null;
                } else {
                    strip(x);
                }
            }
        }
        Value::Array(a) => a.iter_mut().for_each(strip),
        _ => {}
    }
}

/// Routines, workflows, goals, plans and channels, exported as JSON.
pub fn other(state: &State) -> Vec<OldOther> {
    let per_bot = |f: &dyn Fn(&crate::state::Bot) -> Vec<Value>| -> Vec<Value> {
        state
            .bots
            .iter()
            .flat_map(|b| {
                f(b).into_iter()
                    .map(|x| json!({ "bot": b.id, "item": x }))
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    let lists = [
        ("routines", per_bot(&|b| b.routines.clone())),
        ("workflows", state.workflows.clone()),
        ("goals", per_bot(&|b| b.goal.iter().cloned().collect())),
        ("plans", per_bot(&|b| b.plan.iter().cloned().collect())),
        ("channels", state.channels.clone()),
    ];
    lists
        .into_iter()
        .filter(|(_, l)| !l.is_empty())
        .map(|(kind, l)| {
            let mut data = Value::Array(l);
            strip(&mut data);
            let count = data.as_array().map_or(0, Vec::len);
            OldOther {
                kind: kind.into(),
                count,
                data,
            }
        })
        .collect()
}

fn text(v: &Value, k: &str) -> String {
    v.get(k)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The items of `vault.bin`, or none when there is no vault or no key.
/// Returns whether a vault was there but could not be opened.
pub fn vault(folder: &Path, key: Option<&OldKey>) -> (Vec<OldVaultItem>, bool) {
    let Ok(bytes) = std::fs::read(folder.join("vault.bin")) else {
        return (Vec::new(), false);
    };
    let Some(plain) = key.and_then(|k| open_bytes(k, &bytes, VAULT_AAD)) else {
        return (Vec::new(), true);
    };
    let store: Value = serde_json::from_slice(&plain).unwrap_or(Value::Null);
    let items = store
        .get("items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let out = items
        .into_iter()
        .map(|mut it| {
            let kind = text(&it, "kind").to_lowercase();
            let (title, username) = (text(&it, "title"), text(&it, "username"));
            let sites = it
                .get("sites")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            if let Some(o) = it.as_object_mut() {
                for k in [
                    "kind",
                    "title",
                    "sites",
                    "username",
                    "id",
                    "created_ms",
                    "updated_ms",
                ] {
                    o.remove(k);
                }
            }
            OldVaultItem {
                kind,
                title,
                sites,
                username,
                secret: Secret::new(it.to_string()),
            }
        })
        .collect();
    (out, false)
}

fn size_of(p: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(p) else {
        return 0;
    };
    if meta.is_dir() {
        std::fs::read_dir(p)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| size_of(&e.path()))
            .sum()
    } else {
        meta.len()
    }
}

/// What is in the folder and stays behind, with the reason's code.
pub fn skipped(folder: &Path) -> Vec<Skipped> {
    const LEFT: [(&str, &str); 16] = [
        ("browser", "browser_keys"),
        ("browser-profiles", "browser_keys"),
        ("docs.db", "cache"),
        ("docs.db-wal", "cache"),
        ("backups", "cache"),
        ("oplog", "temporary"),
        ("checkpoints", "temporary"),
        ("drops", "temporary"),
        ("logs", "temporary"),
        ("lan-cert.der", "lan_cert"),
        ("lan-key.der", "lan_cert"),
        ("box", "later"),
        ("connectors", "account"),
        ("providers", "account"),
        ("brain-copy.json", "copy_of_brain"),
        ("brain-files", "copy_of_brain"),
    ];
    LEFT.iter()
        .filter_map(|(name, why)| {
            let p = folder.join(name);
            p.exists().then(|| Skipped {
                name: (*name).into(),
                bytes: size_of(&p),
                why: (*why).into(),
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "extras_tests.rs"]
mod tests;
