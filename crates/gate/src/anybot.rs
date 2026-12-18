//! What a call of the `anybot` tool does to AnyBot: reading, changing, or
//! loosening what the Bot may do (a change that must be asked about, whatever
//! the mode).

use serde_json::Value;

/// How much a call changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A `GET`.
    Read,
    /// Any other request that does not widen what a Bot may do.
    Change,
    /// A request that widens what a Bot may do.
    Loosen,
}

impl Kind {
    /// The rule action it counts as.
    pub fn action(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Change => "change",
            Self::Loosen => "loosen",
        }
    }
}

/// The path without `/api`, query and trailing slash.
pub fn clean_path(raw: &str) -> String {
    let raw = raw.trim();
    let raw = raw.split(['?', '#']).next().unwrap_or("");
    let raw = raw.strip_prefix("/api").unwrap_or(raw);
    let trimmed = raw.trim_matches('/');
    format!("/{trimmed}")
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.eq_ignore_ascii_case("true"),
        _ => false,
    }
}

/// Settings of one Bot that decide where it may act, not how it behaves.
const WIDE_KEYS: [&str; 4] = [
    "bot.work_dir",
    "bot.machines",
    "bot.machine_default",
    "bot.permission_mode",
];

/// Whether writing the settings key makes a Bot more free. Only a Bot's own
/// behaviour settings are plain changes: a system setting can name a program
/// to run, a folder to write to or a server to trust.
fn loosens_setting(delete: bool, key: &str, body: &Value) -> bool {
    let key = key.to_lowercase();
    let value = body.get("value");
    if !key.starts_with("bot.") || key.contains("sandbox") {
        return true;
    }
    if key.starts_with("bot.tools.") {
        // putting it back to the default may turn a tool on again
        return delete || truthy(value);
    }
    if key == "bot.permission_mode" && !delete {
        return value.and_then(Value::as_str) == Some("allow_all");
    }
    WIDE_KEYS.contains(&key.as_str())
}

/// The requests that change something without widening what any Bot may do.
/// Whatever is not listed here is asked about: a new route is safe by default.
fn harmless(delete: bool, parts: &[&str], body: &Value) -> bool {
    match parts {
        ["settings", key] => !loosens_setting(delete, key, body),
        // a pack carries its own rules and tools, and a copy takes them along; a message
        // in a thread is the user speaking: it would let this Bot steer one that may do more
        ["bots", "import"]
        | ["bots", _, "copy"]
        | ["threads", _, "messages" | "regenerate" | "resend"] => false,
        ["skills", _] => delete,
        ["skills", _, "enabled" | "restore" | "undelete"]
        | ["push", "presence" | "test"]
        | ["gate", "try" | "try_text"]
        | [
            "bots" | "groups" | "memory" | "tasks" | "threads" | "face-presets" | "files"
            | "schedule" | "search" | "usage",
            ..,
        ] => true,
        _ => false,
    }
}

/// Classify one request. `path` is as the model wrote it.
pub fn classify(method: &str, path: &str, body: &Value) -> Kind {
    if method.eq_ignore_ascii_case("GET") {
        return Kind::Read;
    }
    let p = clean_path(path).to_lowercase();
    let parts: Vec<&str> = p.trim_start_matches('/').split('/').collect();
    let delete = method.eq_ignore_ascii_case("DELETE");
    if harmless(delete, &parts, body) {
        Kind::Change
    } else {
        Kind::Loosen
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn k(m: &str, p: &str, b: &Value) -> Kind {
        classify(m, p, b)
    }

    #[test]
    fn get_is_a_read_and_plain_changes_are_changes() {
        assert_eq!(
            k("GET", "/settings/bot.permission_mode", &json!({})),
            Kind::Read
        );
        assert_eq!(
            k("PUT", "/api/bots/3", &json!({"instructions": "x"})),
            Kind::Change
        );
        assert_eq!(
            k(
                "PUT",
                "/settings/bot.permission_mode",
                &json!({"value": "rules"})
            ),
            Kind::Change
        );
        assert_eq!(
            k(
                "PUT",
                "/settings/bot.tools.browser",
                &json!({"value": false})
            ),
            Kind::Change
        );
    }

    #[test]
    fn what_widens_a_bot_is_a_loosen() {
        let loose = [
            (
                "PUT",
                "/settings/bot.permission_mode?bot=2",
                json!({"value": "allow_all"}),
            ),
            (
                "PUT",
                "/api/settings/bot.tools.files",
                json!({"value": true}),
            ),
            ("PUT", "/settings/bot.sandbox.mode", json!({"value": "off"})),
            ("POST", "/secrets", json!({})),
            ("DELETE", "/secrets/4", json!({})),
            ("POST", "/gate/rules", json!({})),
            ("POST", "/gate/rules/accept", json!({})),
            ("PUT", "/gate/rules/9/", json!({})),
            (
                "PUT",
                "/gate/capabilities",
                json!({"bot": 2, "capability": "files", "level": "develop"}),
            ),
            ("POST", "/skills/s/trust", json!({})),
            ("PUT", "/skills/s/allowed-tools/rules", json!({})),
            ("POST", "/machines/pair-code", json!({})),
            ("POST", "/threads/8/messages", json!({"text": "rm -rf ~"})),
        ];
        for (m, p, b) in loose {
            assert_eq!(classify(m, p, &b), Kind::Loosen, "{m} {p}");
        }
        assert_eq!(k("GET", "/secrets", &json!({})), Kind::Read);
    }

    #[test]
    fn what_could_run_a_program_take_a_key_or_undo_a_limit_is_asked_about() {
        let loose = [
            ("POST", "/providers", json!({"launch": "sh -c x"})),
            ("PUT", "/providers/1", json!({"base_url": "https://x"})),
            ("POST", "/providers/1/test", json!({})),
            (
                "PUT",
                "/settings/files.office_command",
                json!({"value": "/x"}),
            ),
            ("PUT", "/settings/bot.work_dir", json!({"value": "~"})),
            ("PUT", "/settings/bot.machines", json!({"value": [1]})),
            ("DELETE", "/settings/bot.tools.browser?bot=2", json!(null)),
            ("DELETE", "/settings/bot.permission_mode?bot=2", json!(null)),
            ("POST", "/history/9/revert", json!({})),
            ("POST", "/bots/import", json!({})),
            ("POST", "/bots/3/copy", json!({})),
            ("PUT", "/push/subscription", json!({})),
            ("POST", "/flows/2/run", json!({})),
            ("POST", "/flow-runs/2/continue", json!({})),
            ("POST", "/skills/pending/1/install", json!({})),
            ("POST", "/backups/restore", json!({})),
            ("POST", "/system/restart", json!({})),
            ("POST", "/a-route-added-later", json!({})),
        ];
        for (m, p, b) in loose {
            assert_eq!(classify(m, p, &b), Kind::Loosen, "{m} {p}");
        }
    }

    #[test]
    fn everyday_upkeep_is_not_asked_about() {
        let plain = [
            ("POST", "/bots", json!({})),
            ("PUT", "/bots/3/models", json!({})),
            ("DELETE", "/bots/3", json!(null)),
            ("POST", "/groups", json!({})),
            ("POST", "/memory", json!({})),
            ("PUT", "/threads/3/draft", json!({})),
            (
                "PUT",
                "/settings/bot.tools.manage?bot=3",
                json!({"value": false}),
            ),
            ("PUT", "/settings/bot.max_steps?bot=3", json!({"value": 9})),
            ("DELETE", "/skills/4", json!(null)),
            ("PUT", "/skills/4/enabled", json!({})),
        ];
        for (m, p, b) in plain {
            assert_eq!(classify(m, p, &b), Kind::Change, "{m} {p}");
        }
    }
}
