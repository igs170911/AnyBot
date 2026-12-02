//! Building the JSON body of a Messages request.

use serde_json::{Value, json};

use crate::types::{Message, Part, Request, Role, Thinking};

/// Answer length when the caller gives none, not counting thinking.
const DEFAULT_MAX_TOKENS: u32 = 4096;

fn budget(t: Thinking) -> Option<u32> {
    match t {
        Thinking::Auto | Thinking::Fast => None,
        Thinking::Balanced => Some(4096),
        Thinking::Deep => Some(16384),
    }
}

/// Claude models before 4.6 (and Claude 3) still take a fixed thinking
/// budget; later ones reject it and use adaptive thinking with an effort.
/// Unknown names count as new.
fn legacy(model: &str) -> bool {
    let mut nums = model
        .split('-')
        .filter(|w| !w.is_empty() && w.len() <= 2 && w.bytes().all(|b| b.is_ascii_digit()))
        .filter_map(|w| w.parse::<u32>().ok());
    let Some(major) = nums.next() else {
        return false;
    };
    let minor = nums.next().unwrap_or(0);
    major < 4 || (major == 4 && minor < 6)
}

/// Thinking and effort for the level. New models: Fast lowers the effort,
/// Balanced and Deep turn on adaptive thinking (with a readable summary) at
/// medium and high effort. Old models: a fixed budget. `max_tokens` counts
/// thinking too, so the budget is added on top of the answer length.
fn apply_thinking(map: &mut serde_json::Map<String, Value>, req: &Request, wanted: u32) {
    let b = budget(req.thinking);
    if legacy(&req.model) {
        if let Some(b) = b {
            map.insert(
                "thinking".into(),
                json!({ "type": "enabled", "budget_tokens": b }),
            );
        }
    } else {
        let effort = match req.thinking {
            Thinking::Auto => return,
            Thinking::Fast => "low",
            Thinking::Balanced => "medium",
            Thinking::Deep => "high",
        };
        map.insert("output_config".into(), json!({ "effort": effort }));
        if b.is_some() {
            map.insert(
                "thinking".into(),
                json!({ "type": "adaptive", "display": "summarized" }),
            );
        }
    }
    if let Some(b) = b {
        let total = if wanted > b {
            wanted
        } else {
            b.saturating_add(wanted)
        };
        map.insert("max_tokens".into(), json!(total));
    }
}

/// A message's content: a string, or (with pictures or tools) a list of
/// blocks. Tool results come first, as the protocol wants.
fn content_of(m: &Message) -> Value {
    if !m.has_image()
        && !m.has_tools()
        && !m.content.iter().any(|p| matches!(p, Part::Thinking { .. }))
    {
        return Value::String(m.text_joined());
    }
    let block = |p: &Part| -> Option<Value> {
        match p {
            Part::Text(t) => Some(json!({ "type": "text", "text": t })),
            Part::Image { mime, data, .. } => Some(json!({
                "type": "image",
                "source": {
                    "type": "base64",
                    "media_type": mime,
                    "data": crate::base64::encode(data),
                },
            })),
            Part::ToolUse {
                id,
                name,
                args_json,
            } => {
                let input = serde_json::from_str::<Value>(args_json).unwrap_or_else(|_| json!({}));
                Some(json!({ "type": "tool_use", "id": id, "name": name, "input": input }))
            }
            Part::ToolResult {
                id,
                content,
                is_error,
            } => Some(json!({
                "type": "tool_result", "tool_use_id": id, "content": content, "is_error": is_error,
            })),
            Part::Thinking { text, signature } if !signature.is_empty() => {
                Some(json!({ "type": "thinking", "thinking": text, "signature": signature }))
            }
            Part::Thinking { .. } => None,
        }
    };
    let results = m
        .content
        .iter()
        .filter(|p| matches!(p, Part::ToolResult { .. }));
    let thinking = m
        .content
        .iter()
        .filter(|p| matches!(p, Part::Thinking { .. }));
    let rest = m
        .content
        .iter()
        .filter(|p| !matches!(p, Part::ToolResult { .. } | Part::Thinking { .. }));
    Value::Array(
        thinking
            .chain(results)
            .chain(rest)
            .filter_map(block)
            .collect(),
    )
}

/// The JSON body of a streaming request. System messages become the
/// top-level `system` field. `max_tokens` is required by the protocol and
/// also covers thinking (see `apply_thinking`).
pub fn body(req: &Request) -> Value {
    let system: Vec<String> = req
        .messages
        .iter()
        .filter(|m| m.role == Role::System)
        .map(Message::text_joined)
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
            json!({ "role": role, "content": content_of(m) })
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
    apply_thinking(map, req, wanted);
    body
}

#[cfg(test)]
mod tests {
    use super::body;
    use crate::types::{Message, Part, Request, Role};

    #[test]
    fn anthropic_image_block() {
        let mut r = Request::ask("m", "");
        r.messages = vec![Message {
            role: Role::User,
            content: vec![
                Part::Text("看這張".into()),
                Part::Image {
                    name: "a.png".into(),
                    mime: "image/png".into(),
                    data: b"foo".to_vec(),
                },
            ],
        }];
        let b = body(&r);
        let c = &b["messages"][0]["content"];
        assert_eq!(c[0]["type"], "text");
        assert_eq!(c[1]["type"], "image");
        assert_eq!(c[1]["source"]["media_type"], "image/png");
        assert_eq!(c[1]["source"]["data"], "Zm9v");
        // without pictures the content stays a plain string
        let plain = body(&Request::ask("m", "嗨"));
        assert_eq!(plain["messages"][0]["content"], "嗨");
    }
}
