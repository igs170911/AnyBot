//! An old MCP connector as a row of the MCP servers table, linked to no Bot.

use std::collections::HashMap;

use anybot_legacy::OldMcp;
use anybot_store::NewMcp;
use serde_json::{Map, Value, json};

use super::make::Job;

/// A name made of letters, digits, `_` and `-` (no two `_` in a row), at most 40, not taken yet.
fn free_name(old: &str, taken: &[String]) -> String {
    let mut base = String::new();
    for c in old.chars() {
        let c = if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
            c
        } else {
            '_'
        };
        if c == '_' && base.ends_with('_') {
            continue;
        }
        base.push(c);
    }
    let base: String = base.chars().take(36).collect();
    let base = if base.is_empty() {
        "mcp".to_owned()
    } else {
        base
    };
    let mut name = base.clone();
    let mut n = 2;
    while taken.contains(&name) {
        name = format!("{base}-{n}");
        n += 1;
    }
    name
}

/// `env` or `headers` of the old setup: a value that went to the vault is its reference, a text stays.
fn table(config: &Value, field: &str, ids: &HashMap<String, i64>) -> Value {
    let mut out = Map::new();
    let Some(map) = config.get(field).and_then(Value::as_object) else {
        return Value::Object(out);
    };
    for (key, value) in map {
        match ids.get(&format!("{field}.{key}")) {
            Some(id) => {
                out.insert(key.clone(), json!({ "secret": id }));
            }
            None => {
                if let Some(text) = value.as_str().filter(|t| !t.is_empty()) {
                    out.insert(key.clone(), json!(text));
                }
            }
        }
    }
    Value::Object(out)
}

/// The server an old connector becomes: an address makes it `http`, a command `stdio`.
pub(super) fn server_of(m: &OldMcp, ids: &HashMap<String, i64>, taken: &[String]) -> NewMcp {
    let text = |key: &str| {
        m.config
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    let url = text("url");
    let args = match m.config.get("args") {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|i| i.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    };
    NewMcp {
        name: free_name(&m.name, taken),
        transport: if url.is_empty() { "stdio" } else { "http" }.to_owned(),
        command: text("command"),
        args,
        env: table(&m.config, "env", ids),
        url,
        headers: table(&m.config, "headers", ids),
        enabled: true,
    }
}

impl Job<'_> {
    /// Add the connector to the MCP servers (linked to no Bot) and remember it, so taking the import back removes it.
    pub(super) async fn mcp_row(
        &mut self,
        m: &OldMcp,
        ids: &HashMap<String, i64>,
    ) -> Result<(), String> {
        let key = format!("mcp-server:{}", m.name);
        if self.found("mcp", &key).await?.is_some() {
            return Ok(());
        }
        let taken: Vec<String> = self
            .db()
            .list_mcp_servers()
            .await
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|r| r.name)
            .collect();
        let row = self
            .db()
            .add_mcp_server(server_of(m, ids, &taken))
            .await
            .map_err(|e| e.to_string())?;
        self.record("mcp", &key, row.id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn old(config: Value) -> OldMcp {
        OldMcp {
            name: "my tool".into(),
            config,
            secrets: Vec::new(),
        }
    }

    #[test]
    fn a_command_connector_becomes_stdio_with_secret_references() {
        let m = old(
            json!({"command": "npx", "args": ["-y", "pkg", 3], "env": {"KEY": {"secret": "env.KEY"}, "PLAIN": "1"}}),
        );
        let ids = HashMap::from([("env.KEY".to_owned(), 7)]);
        let s = server_of(&m, &ids, &[]);
        assert_eq!(
            (s.name.as_str(), s.transport.as_str()),
            ("my_tool", "stdio")
        );
        assert_eq!(s.args, ["-y", "pkg"]);
        assert_eq!(s.env, json!({"KEY": {"secret": 7}, "PLAIN": "1"}));
        assert!(s.enabled);
    }

    #[test]
    fn an_address_makes_it_http_and_a_taken_name_gets_a_number() {
        let m = old(
            json!({"url": "https://x/mcp", "headers": {"Authorization": {"secret": "headers.Authorization"}}}),
        );
        let ids = HashMap::from([("headers.Authorization".to_owned(), 9)]);
        let s = server_of(&m, &ids, &["my_tool".to_owned()]);
        assert_eq!(
            (s.name.as_str(), s.transport.as_str()),
            ("my_tool-2", "http")
        );
        assert_eq!(s.headers, json!({"Authorization": {"secret": 9}}));
        assert_eq!(free_name("!!!", &[]), "_");
        assert_eq!(free_name("", &[]), "mcp");
    }
}
