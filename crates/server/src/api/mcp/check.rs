//! What a request to add or change an MCP server may say.

use anybot_store::{Db, McpPatch, NewMcp};
use serde_json::{Map, Value, json};

use crate::error::ApiError;

/// Longest server name.
const MAX_NAME: usize = 40;

fn name_ok(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= MAX_NAME
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        && !name.contains("__")
}

fn text(body: &Value, key: &str) -> Result<Option<String>, ApiError> {
    match body.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.trim().to_owned())),
        Some(_) => Err(ApiError::bad("mcp_bad_config")),
    }
}

fn args(body: &Value) -> Result<Option<Vec<String>>, ApiError> {
    match body.get("args") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(items)) => items
            .iter()
            .map(|i| i.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
            .map(Some)
            .ok_or_else(|| ApiError::bad("mcp_bad_config")),
        Some(_) => Err(ApiError::bad("mcp_bad_config")),
    }
}

/// `env` or `headers`: an object whose values are text or `{"secret": <id>}`.
fn table(body: &Value, key: &str) -> Result<Option<Value>, ApiError> {
    let Some(v) = body.get(key).filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let Some(map) = v.as_object() else {
        return Err(ApiError::bad("mcp_bad_config"));
    };
    let mut out = Map::new();
    for (name, value) in map {
        let fine = match value {
            Value::String(_) => true,
            Value::Object(o) => o.len() == 1 && o.get("secret").is_some_and(Value::is_i64),
            _ => false,
        };
        if name.is_empty() || !fine {
            return Err(ApiError::bad("mcp_bad_config"));
        }
        out.insert(name.clone(), value.clone());
    }
    Ok(Some(Value::Object(out)))
}

fn transport(body: &Value) -> Result<Option<String>, ApiError> {
    match text(body, "transport")?.as_deref() {
        None => Ok(None),
        Some(t @ ("stdio" | "http")) => Ok(Some(t.to_owned())),
        Some(_) => Err(ApiError::bad("mcp_bad_config")),
    }
}

fn enabled(body: &Value) -> Result<Option<bool>, ApiError> {
    match body.get("enabled") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(ApiError::bad("mcp_bad_config")),
    }
}

fn name(body: &Value) -> Result<Option<String>, ApiError> {
    match text(body, "name")? {
        Some(n) if !name_ok(&n) => Err(ApiError::bad("mcp_bad_name")),
        other => Ok(other),
    }
}

/// A server whose setup can be used: a program to start, or an address to open.
fn complete(transport: &str, command: &str, url: &str) -> Result<(), ApiError> {
    let fine = match transport {
        "stdio" => !command.is_empty(),
        _ => url.starts_with("http://") || url.starts_with("https://"),
    };
    if fine {
        Ok(())
    } else {
        Err(ApiError::bad("mcp_bad_config"))
    }
}

/// The server a `POST /api/mcp` asks for.
pub(super) fn new_server(body: &Value) -> Result<NewMcp, ApiError> {
    let name = name(body)?.ok_or_else(|| ApiError::bad("mcp_bad_name"))?;
    let transport = transport(body)?.ok_or_else(|| ApiError::bad("mcp_bad_config"))?;
    let command = text(body, "command")?.unwrap_or_default();
    let url = text(body, "url")?.unwrap_or_default();
    complete(&transport, &command, &url)?;
    Ok(NewMcp {
        name,
        transport,
        command,
        args: args(body)?.unwrap_or_default(),
        env: table(body, "env")?.unwrap_or_else(|| json!({})),
        url,
        headers: table(body, "headers")?.unwrap_or_else(|| json!({})),
        enabled: enabled(body)?.unwrap_or(true),
    })
}

/// What a `PATCH /api/mcp/{id}` changes. Whether the result is complete is only known with the stored
/// setup, so a patch that leaves a server unusable is caught when it is tested or first used.
pub(super) fn patch(body: &Value) -> Result<McpPatch, ApiError> {
    Ok(McpPatch {
        name: name(body)?,
        transport: transport(body)?,
        command: text(body, "command")?,
        args: args(body)?,
        env: table(body, "env")?,
        url: text(body, "url")?,
        headers: table(body, "headers")?,
        enabled: enabled(body)?,
    })
}

/// The Bot ids of a request, each a Bot that exists (not deleted), once.
pub(super) async fn bot_list(db: &Db, value: Option<&Value>) -> Result<Vec<i64>, ApiError> {
    let Some(items) = value.filter(|v| !v.is_null()) else {
        return Ok(Vec::new());
    };
    let Some(items) = items.as_array() else {
        return Err(ApiError::bad("bad_members"));
    };
    let mut out: Vec<i64> = Vec::new();
    for item in items {
        let id = item.as_i64().ok_or_else(|| ApiError::bad("bad_members"))?;
        let alive = db
            .get_bot(id)
            .await?
            .is_some_and(|b| b.deleted_ms.is_none());
        if !alive {
            return Err(ApiError::missing("not_found_bot"));
        }
        if !out.contains(&id) {
            out.push(id);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_short_and_plain() {
        assert!(name_ok("my-notes_2"));
        assert!(!name_ok("") && !name_ok("a b") && !name_ok("a__b") && !name_ok(&"x".repeat(41)));
    }

    #[test]
    fn a_new_server_needs_what_its_transport_needs() {
        let ok = json!({"name": "n", "transport": "stdio", "command": "npx", "args": ["-y", "x"]});
        assert_eq!(new_server(&ok).unwrap().args, ["-y", "x"]);
        let no_command = json!({"name": "n", "transport": "stdio"});
        assert!(new_server(&no_command).is_err());
        let bad_url = json!({"name": "n", "transport": "http", "url": "ftp://x"});
        assert!(new_server(&bad_url).is_err());
        let http = json!({"name": "n", "transport": "http", "url": "https://x/mcp", "headers": {"A": {"secret": 3}}});
        assert!(new_server(&http).is_ok());
        let odd_env = json!({"name": "n", "transport": "stdio", "command": "c", "env": {"A": 1}});
        assert!(new_server(&odd_env).is_err());
        let odd_secret = json!({"name": "n", "transport": "stdio", "command": "c", "env": {"A": {"secret": "x"}}});
        assert!(new_server(&odd_secret).is_err());
    }

    #[test]
    fn a_patch_names_only_what_changes() {
        let p = patch(&json!({"enabled": false})).unwrap();
        assert_eq!((p.enabled, p.name, p.command), (Some(false), None, None));
        assert!(patch(&json!({"name": "bad name"})).is_err());
        assert!(patch(&json!({"transport": "pigeon"})).is_err());
    }
}
