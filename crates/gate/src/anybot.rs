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

/// Whether `PUT`ing `body` to the settings key makes a Bot more free.
fn loosens_setting(key: &str, body: &Value) -> bool {
    let key = key.to_lowercase();
    let value = body.get("value");
    key.contains("sandbox")
        || (key == "bot.permission_mode" && value.and_then(Value::as_str) == Some("allow_all"))
        || (key.starts_with("bot.tools.") && truthy(value))
}

/// Classify one request. `path` is as the model wrote it.
pub fn classify(method: &str, path: &str, body: &Value) -> Kind {
    if method.eq_ignore_ascii_case("GET") {
        return Kind::Read;
    }
    let p = clean_path(path).to_lowercase();
    let parts: Vec<&str> = p.trim_start_matches('/').split('/').collect();
    let loosen = match parts.as_slice() {
        ["settings", key] => loosens_setting(key, body),
        ["secrets", ..]
        | ["gate", "rules", ..]
        | ["skills", _, "trust"]
        | ["skills", _, "allowed-tools", "rules"]
        | ["machines", "pair-code"]
        // a message in a thread is the user speaking: it would let this Bot steer one that may do more
        | ["threads", _, "messages" | "regenerate" | "resend"] => true,
        _ => false,
    };
    if loosen { Kind::Loosen } else { Kind::Change }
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
}
