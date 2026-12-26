//! Pictures and `/` commands: what a prompt holds, and the commands listed after `session/new`.

use serde_json::{Value, json};

use super::send;

/// The prompt's blocks as one text; a picture shows as `<MIME N>`, N characters of base64.
pub fn prompt_text(params: &Value) -> String {
    let shown = |b: &Value| {
        let of = |k: &str| b[k].as_str().unwrap_or_default().to_owned();
        match b["data"].as_str() {
            Some(data) => format!("<{} {}>", of("mimeType"), data.len()),
            None => of("text"),
        }
    };
    let blocks = params["prompt"].as_array();
    let all: Vec<String> = blocks.into_iter().flatten().map(shown).collect();
    all.join("\n")
}

/// List three commands, the way claude-agent-acp does right after `session/new`.
pub fn list_commands(session: &Value) {
    let one = |name: &str, description: &str, hint: Value| json!({ "name": name, "description": description, "input": hint });
    send(
        &json!({ "jsonrpc": "2.0", "method": "session/update", "params": {
            "sessionId": session,
            "update": { "sessionUpdate": "available_commands_update", "availableCommands": [
                one("init", "Write a CLAUDE.md for this project", Value::Null),
                one("security-review", "Look for security problems", json!({ "hint": "[path]" })),
                one("review", "Review a pull request", Value::Null),
                one("plugin", "Manage plugins", Value::Null),
            ] },
        }}),
    );
}
