//! Reading an OpenAI-style event stream: chunks into events.

use serde_json::Value;

use crate::error::{ErrorKind, ProviderError};
use crate::http::said_by_service;
use crate::types::{DoneReason, Event, Usage};

/// What one payload means.
#[derive(Debug, PartialEq)]
pub enum Step {
    /// Events to forward now.
    Events(Vec<Event>),
    /// `[DONE]`.
    End,
}

#[derive(Debug, Default)]
struct PartialCall {
    /// The place the service gave it; 0 when it gave none.
    index: u64,
    id: String,
    name: String,
    args: String,
}

/// Turns chunk payloads into events and remembers what is still open.
#[derive(Debug, Default)]
pub struct Parser {
    /// In the order they began.
    calls: Vec<PartialCall>,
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
    let prompt = count(&u["prompt_tokens"]);
    let cache_read = count(cached);
    Usage {
        input: prompt.saturating_sub(cache_read),
        output: count(&u["completion_tokens"]),
        cache_read,
        cache_write: 0,
    }
}

/// The error a stream chunk carries: an object with a code, or just the words. `None` when it carries none.
fn in_stream_error(chunk: &Value) -> Option<ProviderError> {
    let e = &chunk["error"];
    let words = e.as_str().map(str::trim);
    if !e.is_object() && words.is_none_or(str::is_empty) {
        return None;
    }
    let code = e["code"]
        .as_str()
        .or_else(|| e["type"].as_str())
        .or_else(|| chunk["code"].as_str())
        .or(words);
    let kind = code
        .and_then(ErrorKind::from_api_code)
        .unwrap_or(ErrorKind::Other);
    let mut err = ProviderError::new(kind);
    if let Some(said) = words.or_else(|| e["message"].as_str()) {
        err.message = said_by_service(&err.message, said);
    }
    Some(err)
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
        if let Some(e) = in_stream_error(&v) {
            return Err(e);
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
            let slot = self.slot(call);
            let f = &call["function"];
            if let Some(n) = f["name"].as_str() {
                slot.name.push_str(n);
            }
            if let Some(a) = f["arguments"].as_str().filter(|a| !a.is_empty()) {
                slot.args.push_str(a);
                out.push(Event::ToolArgsDelta {
                    id: slot.id.clone(),
                    name: slot.name.clone(),
                    delta: a.to_owned(),
                });
            }
        }
        if let Some(r) = choice["finish_reason"].as_str() {
            self.finish = Some(reason(r));
            self.flush_calls(out);
        }
    }

    /// The call that a piece belongs to. Not every service counts its calls in `index`: some give every one the
    /// same number or none, and then it is a new id that begins the next call (INV-provider-3). Some give each
    /// piece of one call another id, so where there is a number only an id that comes with a name begins one.
    fn slot(&mut self, call: &Value) -> &mut PartialCall {
        let id = call["id"].as_str().unwrap_or("");
        let named = call["function"]["name"]
            .as_str()
            .is_some_and(|n| !n.is_empty());
        let numbered = call["index"].is_u64();
        let index = count(&call["index"]);
        let mine = |c: &PartialCall| !numbered || c.index == index;
        let same_id = self
            .calls
            .iter()
            .rposition(|c| !id.is_empty() && mine(c) && c.id == id);
        let goes_on = |c: &PartialCall| {
            id.is_empty() || c.id.is_empty() || (numbered && !(named && !c.name.is_empty()))
        };
        let at = same_id
            .or_else(|| self.calls.iter().rposition(mine))
            .filter(|at| same_id.is_some() || self.calls.get(*at).is_some_and(goes_on))
            .unwrap_or_else(|| {
                self.calls.push(PartialCall {
                    index,
                    ..PartialCall::default()
                });
                self.calls.len() - 1
            });
        let slot = &mut self.calls[at];
        if slot.id.is_empty() {
            id.clone_into(&mut slot.id);
        }
        slot
    }

    fn flush_calls(&mut self, out: &mut Vec<Event>) {
        let mut calls = std::mem::take(&mut self.calls);
        calls.sort_by_key(|c| c.index);
        for c in calls {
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

#[cfg(test)]
#[path = "sse_tests.rs"]
mod tests;
