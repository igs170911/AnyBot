//! Reading an Anthropic event stream: one JSON event per payload.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::error::{ErrorKind, ProviderError};
use crate::types::{DoneReason, Event, Usage};

#[derive(Debug, Default)]
struct ToolUse {
    id: String,
    name: String,
    args: String,
}

/// Turns payloads into events and remembers what is still open.
#[derive(Debug, Default)]
pub struct Parser {
    tools: BTreeMap<u64, ToolUse>,
    stop: Option<DoneReason>,
    usage: Usage,
    saw_usage: bool,
}

fn reason(s: &str) -> DoneReason {
    match s {
        "end_turn" | "stop_sequence" => DoneReason::Stop,
        "max_tokens" => DoneReason::Length,
        "tool_use" => DoneReason::ToolCalls,
        _ => DoneReason::Other,
    }
}

impl Parser {
    /// Read one payload. Returns the events to forward and whether the
    /// message is over (`message_stop`).
    pub fn feed(&mut self, data: &str) -> Result<(Vec<Event>, bool), ProviderError> {
        let Ok(v) = serde_json::from_str::<Value>(data.trim()) else {
            return Ok((Vec::new(), false));
        };
        let mut out = Vec::new();
        match v["type"].as_str().unwrap_or("") {
            "message_start" => self.add_usage(&v["message"]["usage"]),
            "content_block_start" => self.block_start(&v),
            "content_block_delta" => self.block_delta(&v, &mut out),
            "content_block_stop" => self.block_stop(v["index"].as_u64().unwrap_or(0), &mut out),
            "message_delta" => {
                if let Some(r) = v["delta"]["stop_reason"].as_str() {
                    self.stop = Some(reason(r));
                }
                self.add_usage(&v["usage"]);
            }
            "message_stop" => return Ok((out, true)),
            "error" => {
                let kind = v["error"]["type"]
                    .as_str()
                    .and_then(ErrorKind::from_api_code)
                    .unwrap_or(ErrorKind::Other);
                return Err(ProviderError::new(kind));
            }
            _ => {}
        }
        Ok((out, false))
    }

    /// Take the counts a usage object carries; absent fields keep their value.
    fn add_usage(&mut self, u: &Value) {
        if !u.is_object() {
            return;
        }
        self.saw_usage = true;
        let take = |field: &str, slot: &mut u64| {
            if let Some(n) = u[field].as_u64() {
                *slot = n;
            }
        };
        take("input_tokens", &mut self.usage.input);
        take("output_tokens", &mut self.usage.output);
        take("cache_read_input_tokens", &mut self.usage.cache_read);
        take("cache_creation_input_tokens", &mut self.usage.cache_write);
    }

    fn block_start(&mut self, v: &Value) {
        let b = &v["content_block"];
        if b["type"] == "tool_use" {
            let slot = self
                .tools
                .entry(v["index"].as_u64().unwrap_or(0))
                .or_default();
            slot.id = b["id"].as_str().unwrap_or("").to_owned();
            slot.name = b["name"].as_str().unwrap_or("").to_owned();
        }
    }

    fn block_delta(&mut self, v: &Value, out: &mut Vec<Event>) {
        let d = &v["delta"];
        match d["type"].as_str().unwrap_or("") {
            "text_delta" => {
                if let Some(t) = d["text"].as_str().filter(|t| !t.is_empty()) {
                    out.push(Event::TextDelta { text: t.to_owned() });
                }
            }
            "thinking_delta" => {
                if let Some(t) = d["thinking"].as_str().filter(|t| !t.is_empty()) {
                    out.push(Event::ThinkingDelta { text: t.to_owned() });
                }
            }
            "signature_delta" => {
                if let Some(sig) = d["signature"].as_str().filter(|t| !t.is_empty()) {
                    out.push(Event::ThinkingSignature {
                        signature: sig.to_owned(),
                    });
                }
            }
            "input_json_delta" => {
                let index = v["index"].as_u64().unwrap_or(0);
                if let Some(p) = d["partial_json"].as_str().filter(|p| !p.is_empty()) {
                    let slot = self.tools.entry(index).or_default();
                    slot.args.push_str(p);
                    out.push(Event::ToolArgsDelta {
                        id: slot.id.clone(),
                        name: slot.name.clone(),
                        delta: p.to_owned(),
                    });
                }
            }
            _ => {}
        }
    }

    fn block_stop(&mut self, index: u64, out: &mut Vec<Event>) {
        if let Some(t) = self.tools.remove(&index) {
            let args_json = if t.args.is_empty() {
                "{}".to_owned()
            } else {
                t.args
            };
            out.push(Event::ToolCall {
                id: t.id,
                name: t.name,
                args_json,
            });
        }
    }

    /// Whether the model said why it stopped.
    pub fn has_stop(&self) -> bool {
        self.stop.is_some()
    }

    /// The closing events: usage, then `Done`.
    pub fn finish(&mut self) -> Vec<Event> {
        let mut out = Vec::new();
        if self.saw_usage {
            let u = self.usage;
            out.push(Event::Usage {
                input: u.input,
                output: u.output,
                cache_read: u.cache_read,
                cache_write: u.cache_write,
            });
        }
        out.push(Event::Done {
            reason: self.stop.unwrap_or(DoneReason::Other),
        });
        out
    }
}

#[cfg(test)]
#[path = "sse_tests.rs"]
mod tests;
