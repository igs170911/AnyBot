//! What the model is told about the `anybot` tool (sent to the model, so English).

use anybot_tools::Note;
use serde_json::{Value, json};

pub(super) const DESC: &str = "Read and change AnyBot itself: Bots, groups, settings, model services, skills, permission rules, workflows, machines. It calls AnyBot's own HTTP API (the one the settings pages use) and returns the status line and the JSON. Use it when the user asks to change how AnyBot or a Bot behaves.";

pub(super) const NOTES: &[Note] = &[
    Note::plain(
        "Paths are relative to /api. Main ones: GET /bots, PUT /bots/{id} with {name, description, instructions} (instructions is the persona), GET /groups, GET /providers, GET /skills, GET /gate/rules, GET /flows, GET /machines.",
    ),
    Note::plain(
        "Settings: GET /settings?bot={id} lists every setting of a Bot with its value; GET or PUT /settings/{key}?bot={id} with {\"value\": ...} reads or sets one (omit bot for system settings). Examples: bot.permission_mode (rules, allow_all, ask_all), bot.tools.files.",
    ),
    Note::plain(
        "Read before you change: get the current value, change only what was asked, then tell the user what changed. Without ?bot= a setting is the system default.",
    ),
    Note::plain(
        "Anything that widens permissions (allow_all, turning a tool on, sandbox, secrets, permission rules, trusting a skill, pairing a machine) shows the user an approval card first; wait for the answer and do not retry if it is refused.",
    ),
    Note::plain(
        "Logging in, devices, answering approval cards and revealing secrets are not available to you. To talk to another Bot use ask_bot, not a message through this tool.",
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
