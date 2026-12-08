//! Putting an agent's session in the mode where its own tools ask first.
//!
//! An agent whose tools run without `session/request_permission` cannot be
//! put behind the gate. Each kind has a mode (from what the agents list in
//! `session/new`) that sends its actions through permission questions, or
//! at least through `tool_call` updates AnyBot can count.

use std::time::Duration;

use serde_json::{Value, json};

use super::wire::Peer;

/// The mode id to ask for, by kind of agent:
///
/// | kind | mode | why |
/// |---|---|---|
/// | claude | `default` | Manual: asks before changing anything |
/// | codex | `workspace-write` | edits only its own working folder (AnyBot counts those as its own), asks before writing elsewhere or using the network; `read-only` would ask for every file in that folder too |
/// | gemini | `default` | asks before edits and commands |
/// | cursor | none | its `agent` mode asks through permission questions |
/// | opencode, grok | none | they list no modes |
pub(super) fn preferred(kind: &str) -> Option<&'static str> {
    match kind {
        "claude" | "gemini" => Some("default"),
        "codex" => Some("workspace-write"),
        _ => None,
    }
}

/// What `session/new` says about modes: the ids offered and the current one.
fn offered(made: &Value) -> (Vec<&str>, Option<&str>) {
    let modes = made.get("modes");
    let ids = modes
        .and_then(|m| m.get("availableModes"))
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|m| m["id"].as_str()).collect())
        .unwrap_or_default();
    let current = modes
        .and_then(|m| m.get("currentModeId"))
        .and_then(Value::as_str);
    (ids, current)
}

/// Ask for the preferred mode of `kind` if the agent offers it and is not in
/// it already; returns the mode in the end, if the agent said one.
pub(super) async fn apply(
    peer: &mut Peer,
    session_id: &str,
    made: &Value,
    kind: &str,
    wait: Duration,
) -> Option<String> {
    let (ids, current) = offered(made);
    let want = preferred(kind)?;
    if current == Some(want) || !ids.contains(&want) {
        return current.map(str::to_owned);
    }
    let params = json!({ "sessionId": session_id, "modeId": want });
    let done = super::handshake::request_ok(peer, "session/set_mode", params, wait).await;
    Some(
        if done {
            want
        } else {
            current.unwrap_or_default()
        }
        .to_owned(),
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{offered, preferred};

    #[test]
    fn each_kind_has_its_mode() {
        assert_eq!(preferred("codex"), Some("workspace-write"));
        assert_eq!(preferred("claude"), Some("default"));
        assert_eq!(preferred("grok"), None);
    }

    #[test]
    fn modes_are_read_from_session_new() {
        let made = json!({ "modes": { "currentModeId": "agent",
            "availableModes": [{ "id": "read-only" }, { "id": "agent" }] } });
        assert_eq!(offered(&made), (vec!["read-only", "agent"], Some("agent")));
        assert_eq!(offered(&json!({})), (Vec::new(), None));
    }
}
