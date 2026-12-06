//! An old-format AnyBot folder for tests, shaped like the person's real one (wiki 22 「要搬什麼」, usage-stats): 3 Bots, 3 keys, 3 skills of their own, 5 pages, 4 connectors, 2 memories.

use std::path::Path;

use serde_json::{Value, json};
use zeroize::Zeroizing;

use crate::seal::{OldKey, VAULT_AAD, seal_bytes, seal_text};

/// The old key, as `vault.key` holds it.
pub const KEY_HEX: &str = "6b6579206f6620746865206f6c642076657273696f6e20666f72207465737473";
/// The opened key of the `custom` service: must never show in a preview, report or log.
pub const CANARY: &str = "sk-canary-0f1e2d3c4b5a";
/// When the first message was written (ms).
pub const T0: i64 = 1_762_300_000_000;

/// How the folder is made.
#[derive(Debug, Clone)]
pub struct Shape {
    /// Prompt–reply–tool-result rounds in Master's open chat (each brings 2 messages).
    pub rounds: usize,
    /// Write `vault.key` (the Docker case: no keyring in the container).
    pub key_file: bool,
    /// Make it a screen end of this brain.
    pub brain_id: Option<String>,
    /// Add a `vault.bin` with one login.
    pub vault: bool,
}

impl Default for Shape {
    fn default() -> Self {
        Self {
            rounds: 26,
            key_file: true,
            brain_id: None,
            vault: false,
        }
    }
}

fn key() -> OldKey {
    crate::seal::key_from_hex(KEY_HEX).unwrap_or_else(|| Zeroizing::new([0; 32]))
}

fn sealed(plain: &str, n: u8) -> String {
    seal_text(&key(), plain, [n; 12])
}

fn write(path: &Path, v: &Value) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, v.to_string());
}

fn msg(role: &str, text: &str, at: i64) -> Value {
    json!({ "role": role, "text": text, "at": at })
}

fn rounds(n: usize) -> Vec<Value> {
    let mut out = Vec::new();
    for i in 0..n {
        let at = T0 + i64::try_from(i).unwrap_or(0) * 60_000;
        out.push(msg("User", &format!("question {i}"), at));
        let mut reply = msg("Assistant", &format!("answer {i}"), at + 1000);
        reply["tool_calls"] = json!([{ "id": "c", "name": "browser",
            "args": json!({ "action": "open", "url": format!("https://example.com/{i}") }).to_string() }]);
        out.push(reply);
        out.push(
            json!({ "role": "Tool", "text": "page text", "tool_call_id": "c", "at": at + 2000 }),
        );
    }
    out
}

fn bots(rounds_n: usize, folder: &Path) -> Value {
    write(
        &folder.join("chats/bot-8.json"),
        &json!({ "messages": rounds(rounds_n) }),
    );
    write(
        &folder.join("chats/bot-2.json"),
        &json!({ "messages": [msg("User", "and now?", T0 + 3000), msg("Assistant", "done", T0 + 4000)],
                 "archived": 2 }),
    );
    write(
        &folder.join("chats/archive/bot-2/000000000-2.json"),
        &json!([
            msg("User", "first", T0),
            msg("Assistant", "hello", T0 + 1000)
        ]),
    );
    write(
        &folder.join("chats/threads/bot-2.json"),
        &json!([[
            "Trip plan",
            [
                msg("User", "plan a trip", T0 - 99_000),
                msg("Assistant", "sure", 0)
            ]
        ]]),
    );
    json!([
        { "id": 8, "name": "Master", "description": "main helper", "soul": "Be calm.",
          "instructions": "Help Dan.", "strengths": "browsing", "not_for": "taxes",
          "shape": "star", "color": "#c96442", "provider": "Custom", "model": "qwen3.8-flash-next",
          "fallbacks": [{ "provider": "Xai", "model": "grok-4" }], "thinking": "high",
          "tools_enabled": true, "allow_rules": ["shell:ls *", "browser:*"],
          "skills": ["notes-helper"], "memories": ["prefers short answers"] },
        { "id": 2, "name": "Bot", "shape": "nope", "color": "red", "provider": "OpenCodeGo",
          "model": "kimi-k3", "memories": ["lives in Taipei"], "abilities": ["web", "browser"] },
        { "id": 4, "name": "Local model", "shape": "blob", "color": "#4a7bd0",
          "provider": "Ollama", "model": "llama3.2" }
    ])
}

fn skills(folder: &Path) -> Value {
    let md =
        |name: &str| format!("---\nname: {name}\ndescription: about {name}\n---\nDo {name}.\n");
    for name in ["notes-helper", "daily-brief"] {
        let _ = std::fs::create_dir_all(folder.join("skills").join(name).join("scripts"));
        let _ = std::fs::write(folder.join("skills").join(name).join("SKILL.md"), md(name));
    }
    let _ = std::fs::write(
        folder.join("skills/notes-helper/scripts/run.sh"),
        "echo hi\n",
    );
    let _ = std::fs::create_dir_all(folder.join("skills/pdf"));
    let _ = std::fs::write(folder.join("skills/pdf/SKILL.md"), md("pdf"));
    let builtin = [
        "pdf",
        "xlsx",
        "docx",
        "pptx",
        "web-design",
        "deep-research",
        "browser-automation",
        "skill-creator",
    ];
    let mut list: Vec<Value> = builtin
        .iter()
        .map(|n| json!({ "name": n, "description": "", "instructions": "", "source": format!("builtin:{n}") }))
        .collect();
    list.push(json!({ "name": "notes-helper", "description": "notes", "instructions": "" }));
    list.push(
        json!({ "name": "trip-planner", "description": "plans trips", "instructions": "Plan it." }),
    );
    list.push(json!({ "name": "daily-brief", "description": "brief", "instructions": "" }));
    Value::Array(list)
}

fn pages() -> Value {
    let page = |id: u64, bot: u64| {
        json!({ "id": id, "bot": bot, "title": format!("Page {id}"),
        "body": format!("# Page {id}\n\nbody"), "created": T0 + 10, "updated": T0 + 20, "revision": 1 })
    };
    let mut list = vec![page(1, 1), page(2, 1), page(3, 6), page(4, 6), page(5, 8)];
    list[4]["revision"] = json!(2);
    list[4]["history"] =
        json!([{ "revision": 1, "at": T0 + 10, "title": "Page 5", "body": "first draft" }]);
    Value::Array(list)
}

fn mcp() -> Value {
    json!([
        { "name": "fetch", "command": "uvx", "args": ["mcp-server-fetch"], "enabled": true,
          "env": { "API_KEY": sealed("mcp-secret-1", 9) } },
        { "name": "thinking", "command": "npx", "args": ["-y", "thinking"], "enabled": true },
        { "name": "playwright", "command": "npx", "args": ["@playwright/mcp"], "enabled": true },
        { "name": "time", "command": "uvx", "args": ["mcp-server-time"], "enabled": true }
    ])
}

/// Write the folder into `dir`.
pub fn write_old_folder(dir: &Path, shape: &Shape) {
    let _ = std::fs::create_dir_all(dir);
    let state = json!({
        "bots": bots(shape.rounds, dir),
        "providers": {
            "custom": { "api_key": sealed(CANARY, 1), "base_url": "http://10.0.0.9:8080/v1" },
            "opencode-go": { "api_key": sealed("sk-ocg-2", 2) },
            "xai": { "api_key": sealed("xai-3", 3) },
            "ollama": { "base_url": "http://10.0.0.7:11434/v1" }
        },
        "skills": skills(dir),
        "pages": pages(),
        "mcp_servers": mcp(),
        "direct_mode": true, "smart_mode": true, "auto_review": true,
        "remote": { "brain_id": shape.brain_id.clone().unwrap_or_default() },
    });
    write(&dir.join("state.json"), &state);
    if shape.key_file {
        let _ = std::fs::write(dir.join("vault.key"), KEY_HEX);
    }
    if shape.vault {
        let store = json!({ "items": [{ "id": 1, "kind": "Login", "title": "Shop",
            "sites": ["shop.example"], "username": "dan", "password": "pw-vault" }] });
        let mut bytes = vec![5u8; 12];
        bytes.extend(seal_bytes(
            &key(),
            store.to_string().as_bytes(),
            VAULT_AAD,
            [5; 12],
        ));
        let _ = std::fs::write(dir.join("vault.bin"), bytes);
    }
    let _ = anybot_store::write_old_memory_db(
        &dir.join("memory.db"),
        &[(8, "an old deleted note", "fact", T0, T0 + 5)],
    );
    let _ = std::fs::create_dir_all(dir.join("browser/Default"));
    let _ = std::fs::write(dir.join("browser/Default/Cookies"), [0u8; 64]);
    let _ = std::fs::write(dir.join("docs.db"), [0u8; 128]);
}
