//! Building the JSON body of a Messages request.

use serde_json::{Value, json};

use crate::types::{Message, Part, Request, Role, Thinking, output_cap};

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
/// thinking too and must stay above the budget: a cap (`OUTPUT_CAP`) larger
/// than the budget already covers it, else the budget is added on top.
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

/// Mark the end of the conversation as a cache breakpoint, so the next
/// step of the same conversation reads everything before it from the cache.
fn mark_cache_tail(mut messages: Vec<Value>) -> Vec<Value> {
    let Some(last) = messages.last_mut() else {
        return messages;
    };
    let mark = json!({ "type": "ephemeral" });
    if let Some(text) = last
        .get("content")
        .and_then(Value::as_str)
        .map(str::to_owned)
    {
        last["content"] = json!([{ "type": "text", "text": text, "cache_control": mark }]);
        return messages;
    }
    if let Some(blocks) = last.get_mut("content").and_then(Value::as_array_mut)
        && let Some(b) = blocks.iter_mut().rev().find(|b| b["type"] != "thinking")
    {
        b["cache_control"] = mark;
    }
    messages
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
    let messages = mark_cache_tail(messages);
    let wanted = req.max_tokens.unwrap_or_else(|| output_cap(&req.model));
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
        // the system prompt stays the same for a whole conversation: cached
        let block = json!({ "type": "text", "text": system.join("\n\n"), "cache_control": { "type": "ephemeral" } });
        map.insert("system".into(), json!([block]));
    }
    if !req.tools.is_empty() {
        let mut tools: Vec<Value> = req
            .tools
            .iter()
            .map(|t| json!({ "name": t.name, "description": t.description, "input_schema": t.parameters }))
            .collect();
        // mark the last tool definition as a cache breakpoint so the large fixed tool schemas stay cached
        // even when system prompt sections (memories, skills) change across turns
        if let Some(last) = tools.last_mut() {
            last["cache_control"] = json!({ "type": "ephemeral" });
        }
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
        // the last message is where the cache breakpoint goes
        let plain = body(&Request::ask("m", "嗨"));
        assert_eq!(plain["messages"][0]["content"][0]["text"], "嗨");
    }

    #[test]
    fn the_system_prompt_and_the_end_of_the_conversation_are_cached() {
        let mut r = Request::ask("m", "二");
        r.messages.insert(0, Message::text(Role::System, "固定的"));
        r.messages.insert(1, Message::text(Role::User, "一"));
        r.messages.insert(2, Message::text(Role::Assistant, "好"));
        let b = body(&r);
        assert_eq!(b["system"][0]["text"], "固定的");
        assert_eq!(b["system"][0]["cache_control"]["type"], "ephemeral");
        // earlier messages are sent as they are; only the last is marked
        assert_eq!(b["messages"][0]["content"], "一");
        assert_eq!(
            b["messages"][2]["content"][0]["cache_control"]["type"],
            "ephemeral"
        );
    }

    #[test]
    fn the_last_tool_definition_carries_a_cache_breakpoint() {
        let mut r = Request::ask("m", "hi");
        r.tools = vec![
            crate::types::Tool {
                name: "a".into(),
                description: "first".into(),
                parameters: serde_json::json!({"type": "object"}),
            },
            crate::types::Tool {
                name: "b".into(),
                description: "second".into(),
                parameters: serde_json::json!({"type": "object"}),
            },
        ];
        let b = body(&r);
        assert!(b["tools"][0].get("cache_control").is_none());
        assert_eq!(b["tools"][1]["cache_control"]["type"], "ephemeral");
    }
}
