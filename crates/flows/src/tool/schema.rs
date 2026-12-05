//! The arguments of the workflow tool, as the model sees them (the old
//! version's `workflow::spec`, with the new card kinds).

use serde_json::{Value, json};

use crate::tool_words as w;

fn step() -> Value {
    json!({
        "type": "object",
        "properties": {
            "kind": { "type": "string", "enum": ["prompt", "material", "bot", "model", "check", "approve", "output"], "description": w::ARG_KIND },
            "bot": { "type": "string" },
            "task": { "type": "string" },
            "prompt": { "type": "string" },
            "condition": { "type": "string" },
            "text": { "type": "string" },
            "files": { "type": "array", "items": { "type": "string" } },
            "hand_files": { "type": "boolean" },
            "model": { "type": "string" },
            "provider": { "type": "string" },
            "system": { "type": "string" },
            "notify": { "type": "boolean" },
            "save": { "type": "boolean" },
            "after": { "type": "integer", "description": w::ARG_AFTER },
            "port": { "type": "string", "enum": ["yes", "no"], "description": w::ARG_PORT },
            "branch": { "type": "boolean", "description": w::ARG_BRANCH },
        },
        "required": ["kind"],
    })
}

fn change() -> Value {
    json!({
        "type": "object",
        "properties": {
            "step": { "type": "integer" },
            "bot": { "type": "string" },
            "task": { "type": "string" },
            "prompt": { "type": "string" },
            "condition": { "type": "string" },
            "text": { "type": "string" },
            "files": { "type": "array", "items": { "type": "string" } },
            "hand_files": { "type": "boolean" },
            "model": { "type": "string" },
            "system": { "type": "string" },
            "notify": { "type": "boolean" },
            "save": { "type": "boolean" },
        },
        "required": ["step"],
    })
}

fn schedule() -> Value {
    json!({
        "type": "object",
        "description": w::ARG_SCHEDULE,
        "properties": {
            "freq": { "type": "string", "enum": ["once", "minutes", "hours", "days", "weeks", "months", "years"] },
            "every": { "type": "integer" },
            "time": { "type": "string" },
            "date": { "type": "string" },
            "days": { "type": "array", "items": { "type": "string", "enum": ["mo", "tu", "we", "th", "fr", "sa", "su"] } },
            "day": { "type": "integer" },
            "nth": { "type": "object", "properties": { "week": { "type": "integer" }, "day": { "type": "string" } } },
            "month": { "type": "integer" },
        },
        "required": ["freq"],
    })
}

/// The JSON schema of the tool's arguments.
pub fn schema() -> Value {
    let pair = json!({ "type": "array", "items": { "type": "array" } });
    json!({
        "type": "object",
        "properties": {
            "action": { "type": "string", "enum": ["list", "show", "create", "edit", "run", "stop", "delete"], "description": w::ARG_ACTION },
            "id": { "type": "integer", "description": w::ARG_ID },
            "name": { "type": "string", "description": w::ARG_NAME },
            "schedule": schedule(),
            "manual_only": { "type": "boolean", "description": w::ARG_MANUAL },
            "steps": { "type": "array", "items": step(), "description": w::ARG_STEPS },
            "change": { "type": "array", "items": change(), "description": w::ARG_CHANGE },
            "remove": { "type": "array", "items": { "type": "integer" }, "description": w::ARG_REMOVE },
            "connect": { "type": "array", "items": pair, "description": w::ARG_CONNECT },
            "disconnect": { "type": "array", "items": pair, "description": w::ARG_DISCONNECT },
            "notes": { "type": "array", "description": w::ARG_NOTES, "items": {
                "type": "object",
                "properties": {
                    "text": { "type": "string" },
                    "near": { "type": "integer" },
                    "color": { "type": "string", "enum": ["orange", "yellow", "green", "blue", "pink", "grey"] },
                },
                "required": ["text"],
            } },
            "tidy": { "type": "boolean", "description": w::ARG_TIDY },
        },
        "required": ["action"],
    })
}

#[cfg(test)]
mod tests {
    // FR-wf-21: every action of the old tool, and the card kinds of FR-wf-3
    #[test]
    fn the_schema_lists_every_action_and_card_kind() {
        let s = super::schema();
        let actions = &s["properties"]["action"]["enum"];
        assert_eq!(actions.as_array().map(Vec::len), Some(7));
        let kinds = &s["properties"]["steps"]["items"]["properties"]["kind"]["enum"];
        for k in [
            "prompt", "material", "bot", "model", "check", "approve", "output",
        ] {
            assert!(
                kinds.as_array().is_some_and(|a| a.iter().any(|x| x == k)),
                "{k}"
            );
        }
        assert_eq!(s["required"], serde_json::json!(["action"]));
    }
}
