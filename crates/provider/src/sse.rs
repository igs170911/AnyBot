//! Reading an OpenAI-style event stream: lines, then chunks, then events.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::error::{ErrorKind, ProviderError};
use crate::types::{DoneReason, Event, Usage};

/// Splits bytes into `data:` payloads, however the network cut them.
#[derive(Debug, Default)]
pub struct Lines {
    buf: Vec<u8>,
}

impl Lines {
    /// Add bytes; returns the payload of every complete `data:` line.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<String> {
        self.buf.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(end) = self.buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=end).collect();
            let text = String::from_utf8_lossy(&line);
            let text = text.trim_end_matches(['\n', '\r']);
            if let Some(rest) = text.strip_prefix("data:") {
                out.push(rest.strip_prefix(' ').unwrap_or(rest).to_owned());
            }
        }
        out
    }
}

/// What one payload means.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    /// Events to forward now.
    Events(Vec<Event>),
    /// `[DONE]`.
    End,
}

#[derive(Debug, Default)]
struct PartialCall {
    id: String,
    name: String,
    args: String,
}

/// Turns chunk payloads into events and remembers what is still open.
#[derive(Debug, Default)]
pub struct Parser {
    calls: BTreeMap<u64, PartialCall>,
    finish: Option<DoneReason>,
    usage: Option<Usage>,
}

fn reason(s: &str) -> DoneReason {
    match s {
        "stop" => DoneReason::Stop,
        "length" => DoneReason::Length,
        "tool_calls" | "function_call" => DoneReason::ToolCalls,
        _ => DoneReason::Other,
    }
}

fn count(v: &Value) -> u64 {
    v.as_u64().unwrap_or(0)
}

fn usage_of(u: &Value) -> Usage {
    let details = &u["prompt_tokens_details"]["cached_tokens"];
    let cached = if details.is_null() {
        &u["prompt_cache_hit_tokens"]
    } else {
        details
    };
    Usage {
        input: count(&u["prompt_tokens"]),
        output: count(&u["completion_tokens"]),
        cache_read: count(cached),
        cache_write: 0,
    }
}

/// The error a stream chunk carries in an `error` object, by its code.
fn in_stream_error(e: &Value) -> ProviderError {
    let code = e["code"].as_str().or_else(|| e["type"].as_str());
    ProviderError::new(
        code.and_then(ErrorKind::from_api_code)
            .unwrap_or(ErrorKind::Other),
    )
}

impl Parser {
    /// Read one payload (the text after `data:`).
    pub fn feed(&mut self, data: &str) -> Result<Step, ProviderError> {
        let data = data.trim();
        if data == "[DONE]" {
            return Ok(Step::End);
        }
        let Ok(v) = serde_json::from_str::<Value>(data) else {
            return Ok(Step::Events(Vec::new()));
        };
        if v["error"].is_object() {
            return Err(in_stream_error(&v["error"]));
        }
        let mut out = Vec::new();
        if v["usage"].is_object() {
            self.usage = Some(usage_of(&v["usage"]));
        }
        if let Some(choice) = v["choices"].get(0) {
            self.read_choice(choice, &mut out);
        }
        Ok(Step::Events(out))
    }

    fn read_choice(&mut self, choice: &Value, out: &mut Vec<Event>) {
        let delta = &choice["delta"];
        let thinking = delta["reasoning_content"]
            .as_str()
            .or_else(|| delta["reasoning"].as_str());
        if let Some(t) = thinking.filter(|t| !t.is_empty()) {
            out.push(Event::ThinkingDelta { text: t.to_owned() });
        }
        if let Some(t) = delta["content"].as_str().filter(|t| !t.is_empty()) {
            out.push(Event::TextDelta { text: t.to_owned() });
        }
        for call in delta["tool_calls"].as_array().into_iter().flatten() {
            let slot = self.calls.entry(count(&call["index"])).or_default();
            if let Some(id) = call["id"].as_str() {
                id.clone_into(&mut slot.id);
            }
            let f = &call["function"];
            if let Some(n) = f["name"].as_str() {
                slot.name.push_str(n);
            }
            if let Some(a) = f["arguments"].as_str() {
                slot.args.push_str(a);
            }
        }
        if let Some(r) = choice["finish_reason"].as_str() {
            self.finish = Some(reason(r));
            self.flush_calls(out);
        }
    }

    fn flush_calls(&mut self, out: &mut Vec<Event>) {
        for (_, c) in std::mem::take(&mut self.calls) {
            let args_json = if c.args.is_empty() {
                "{}".to_owned()
            } else {
                c.args
            };
            out.push(Event::ToolCall {
                id: c.id,
                name: c.name,
                args_json,
            });
        }
    }

    /// Whether the model said why it stopped.
    pub fn has_finish(&self) -> bool {
        self.finish.is_some()
    }

    /// The closing events: leftover tool calls, usage, then `Done`.
    pub fn finish(&mut self) -> Vec<Event> {
        let mut out = Vec::new();
        self.flush_calls(&mut out);
        if let Some(u) = self.usage.take() {
            out.push(Event::Usage {
                input: u.input,
                output: u.output,
                cache_read: u.cache_read,
                cache_write: u.cache_write,
            });
        }
        out.push(Event::Done {
            reason: self.finish.unwrap_or(DoneReason::Other),
        });
        out
    }
}
