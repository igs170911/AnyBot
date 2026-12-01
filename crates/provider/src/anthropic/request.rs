//! Building the JSON body of a Messages request.

use serde_json::{Value, json};

use crate::types::{Part, Request, Role, Thinking};

/// Answer length when the caller gives none, not counting thinking.
const DEFAULT_MAX_TOKENS: u32 = 4096;

fn budget(t: Thinking) -> Option<u32> {
    match t {
        Thinking::Auto | Thinking::Fast => None,
        Thinking::Balanced => Some(4096),
        Thinking::Deep => Some(16384),
    }
}

fn text_of(content: &[Part]) -> String {
    content
        .iter()
        .map(|Part::Text(t)| t.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The JSON body of a streaming request. System messages become the
/// top-level `system` field. `max_tokens` is required by the protocol and
/// must exceed the thinking budget, so the budget is added on top of it.
pub fn body(req: &Request) -> Value {
    let system: Vec<String> = req
        .messages
        .iter()
        .filter(|m| m.role == Role::System)
        .map(|m| text_of(&m.content))
        .collect();
    let messages: Vec<Value> = req
        .messages
        .iter()
        .filter(|m| m.role != Role::System)
        .map(|m| {
            let role = if m.role == Role::Assistant {
                "assistant"
            } else {
                "user"
            };
            json!({ "role": role, "content": text_of(&m.content) })
        })
        .collect();
    let wanted = req.max_tokens.unwrap_or(DEFAULT_MAX_TOKENS);
    let mut body = json!({
        "model": req.model,
        "messages": messages,
        "stream": true,
        "max_tokens": wanted,
    });
    let Some(map) = body.as_object_mut() else {
        return body;
    };
    if !system.is_empty() {
        map.insert("system".into(), json!(system.join("\n\n")));
    }
    if !req.tools.is_empty() {
        let tools: Vec<Value> = req
            .tools
            .iter()
            .map(|t| json!({ "name": t.name, "description": t.description, "input_schema": t.parameters }))
            .collect();
        map.insert("tools".into(), Value::Array(tools));
    }
    if let Some(b) = budget(req.thinking) {
        map.insert(
            "thinking".into(),
            json!({ "type": "enabled", "budget_tokens": b }),
        );
        let total = if wanted > b {
            wanted
        } else {
            b.saturating_add(wanted)
        };
        map.insert("max_tokens".into(), json!(total));
    }
    body
}
