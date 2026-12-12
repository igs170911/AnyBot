//! What the model is told about the `anybot` tool (sent to the model, so English).

use anybot_tools::Note;
use serde_json::{Value, json};

pub(super) const DESC: &str = "Read and change AnyBot via its internal /api (Bots, groups, settings, providers, skills, rules, flows, machines).";

pub(super) const NOTES: &[Note] = &[
    Note::plain(
        "Paths are under /api: /bots, /groups, /providers, /skills, /gate/rules, /flows, /machines.",
    ),
    Note::plain(
        "Settings: GET /settings?bot={id}, GET/PUT /settings/{key}?bot={id} with {\"value\":...} (omit bot for system default).",
    ),
    Note::plain("Read before changing; change only what was asked."),
    Note::plain("Permission-widening changes show an approval card; do not retry if refused."),
    Note::plain(
        "Auth, devices, approvals and secret reveals are blocked. Use ask_bot to message another Bot.",
    ),
];

pub(super) fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "method": {"type": "string", "enum": ["GET", "POST", "PUT", "PATCH", "DELETE"]},
            "path": {"type": "string", "description": "Under /api, with the query, e.g. /settings/bot.permission_mode?bot=2"},
            "body": {"type": "object", "description": "JSON body of POST, PUT and PATCH"}
        },
        "required": ["method", "path"]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tool_takes_a_method_and_a_path_and_maybe_a_body() {
        let s = schema();
        assert_eq!(s["required"], json!(["method", "path"]));
        let methods = s["properties"]["method"]["enum"].as_array().unwrap();
        assert!(methods.contains(&json!("DELETE")) && methods.len() == 5);
        assert_eq!(s["properties"]["body"]["type"], "object");
        assert!(NOTES.len() >= 5);
    }
}
