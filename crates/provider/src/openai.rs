//! The adapter for services that speak the OpenAI chat protocol.

#[cfg(test)]
mod args_once_tests;
#[cfg(test)]
mod args_props_tests;
#[cfg(test)]
mod cache_key_tests;
pub(crate) mod cap;
mod credit;
mod sse;

#[cfg(test)]
mod tests;

use std::time::Instant;

use reqwest::RequestBuilder;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::error::{ErrorKind, ProviderError};
use crate::http::{Failure, client, get_json, list_with_retries, next_chunk, send_all, send_ok};
use crate::lines::Lines;
use crate::retry::{Backoff, MAX_RETRIES};
use crate::timeouts::Timeouts;
use crate::types::{Event, Message, Part, Request, Role, Thinking, output_cap};
use cap::Cap;
pub use credit::Credit;
use sse::{Parser, Step};

/// One OpenAI-compatible service. Cheap to clone.
#[derive(Clone)]
pub struct OpenAi {
    base: String,
    key: Option<String>,
    http: reqwest::Client,
    timeouts: Timeouts,
    backoff: Backoff,
    /// The conversation of the chat being made, for a service that has to be told ([`crate::opencode`]).
    conversation: Option<String>,
}

fn role(r: Role) -> &'static str {
    match r {
        Role::System => "system",
        Role::User => "user",
        Role::Assistant => "assistant",
    }
}

/// Models (`base|model`) that answered 400 to `reasoning_effort`. Kept for
/// as long as the program runs; one refusal is enough to stop sending it.
static NO_REASONING: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
/// Models (`base|model`) that answered 400 to `prompt_cache_key`.
static NO_CACHE_KEY: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

fn refusal_key(base: &str, model: &str) -> String {
    format!("{}|{model}", base.trim_end_matches('/'))
}

fn refused_in(store: &std::sync::Mutex<Vec<String>>, base: &str, model: &str) -> bool {
    let key = refusal_key(base, model);
    store.lock().is_ok_and(|all| all.contains(&key))
}

fn remember_in(store: &std::sync::Mutex<Vec<String>>, base: &str, model: &str) {
    if let Ok(mut all) = store.lock() {
        let key = refusal_key(base, model);
        if !all.contains(&key) {
            all.push(key);
        }
    }
}

/// Stable ASCII routing key for OpenAI prompt caching (≤ 64 chars).
pub(crate) fn cache_key(session: &str) -> Option<String> {
    let s = session.trim();
    if s.is_empty() {
        return None;
    }
    let clean = s
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':'));
    if clean && s.len() <= 55 {
        return Some(format!("anybot-s-{s}"));
    }
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    Some(format!("anybot-s-{hash:016x}"))
}

fn effort(t: Thinking) -> Option<&'static str> {
    match t {
        Thinking::Auto => None,
        Thinking::Fast => Some("low"),
        Thinking::Balanced => Some("medium"),
        Thinking::Deep => Some("high"),
    }
}

/// A message's content: a string, or (with pictures) a list of parts.
fn content_of(m: &Message) -> Value {
    if !m.has_image() {
        return Value::String(m.text_joined());
    }
    let parts: Vec<Value> = m
        .content
        .iter()
        .filter_map(|p| match p {
            Part::Text(t) => Some(json!({ "type": "text", "text": t })),
            Part::Image { mime, data, .. } => Some(json!({
                "type": "image_url",
                "image_url": { "url": format!("data:{mime};base64,{}", crate::base64::encode(data)) },
            })),
            _ => None,
        })
        .collect();
    Value::Array(parts)
}

/// A copy of `m` with only the parts `keep` accepts.
fn only(m: &Message, keep: impl Fn(&Part) -> bool) -> Message {
    Message {
        role: m.role,
        content: m.content.iter().filter(|p| keep(p)).cloned().collect(),
    }
}

/// The wire messages of one message: tool results become `tool` messages of
/// their own, tool calls ride on the assistant message.
fn wire_messages(m: &Message, out: &mut Vec<Value>) {
    if !m.has_tools() {
        out.push(json!({ "role": role(m.role), "content": content_of(m) }));
        return;
    }
    for p in &m.content {
        if let Part::ToolResult { id, content, .. } = p {
            out.push(json!({ "role": "tool", "tool_call_id": id, "content": content }));
        }
    }
    let rest = only(m, |p| {
        !matches!(p, Part::ToolResult { .. } | Part::ToolUse { .. })
    });
    let calls: Vec<Value> = m
        .content
        .iter()
        .filter_map(|p| match p {
            Part::ToolUse {
                id,
                name,
                args_json,
            } => Some(json!({
                "id": id, "type": "function",
                "function": { "name": name, "arguments": args_json },
            })),
            _ => None,
        })
        .collect();
    let has_words = rest
        .content
        .iter()
        .any(|p| !matches!(p, Part::Thinking { .. }));
    if calls.is_empty() && !has_words {
        return;
    }
    let content = if has_words {
        content_of(&rest)
    } else {
        Value::Null
    };
    let mut msg = json!({ "role": role(m.role), "content": content });
    if !calls.is_empty()
        && let Some(map) = msg.as_object_mut()
    {
        map.insert("tool_calls".into(), Value::Array(calls));
    }
    out.push(msg);
}

/// The JSON body of a streaming chat request.
fn chat_body(req: &Request) -> Value {
    let mut messages: Vec<Value> = Vec::new();
    for m in &req.messages {
        wire_messages(m, &mut messages);
    }
    let mut body = json!({
        "model": req.model,
        "messages": messages,
        "stream": true,
        "stream_options": { "include_usage": true },
    });
    if let Some(map) = body.as_object_mut() {
        if !req.tools.is_empty() {
            let tools: Vec<Value> = req
                .tools
                .iter()
                .map(|t| {
                    json!({ "type": "function", "function": {
                        "name": t.name, "description": t.description, "parameters": t.parameters,
                    }})
                })
                .collect();
            map.insert("tools".into(), Value::Array(tools));
        }
        if let Some(e) = effort(req.thinking) {
            map.insert("reasoning_effort".into(), json!(e));
        }
        if let Some(key) = req.session.as_deref().and_then(cache_key) {
            map.insert("prompt_cache_key".into(), json!(key));
        }
    }
    body
}

impl std::fmt::Debug for OpenAi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenAi")
            .field("base", &self.base)
            .field("key", &self.key.as_ref().map(|_| "set"))
            .finish_non_exhaustive()
    }
}

impl OpenAi {
    /// A client for `base_url` (e.g. `http://host:11434/v1`).
    pub fn new(
        base_url: &str,
        api_key: Option<String>,
        timeouts: Timeouts,
        backoff: Backoff,
    ) -> Result<Self, ProviderError> {
        let http = client(&timeouts)?;
        Ok(Self {
            base: base_url.trim_end_matches('/').to_owned(),
            key: api_key,
            http,
            timeouts,
            backoff,
            conversation: None,
        })
    }

    fn with_auth(&self, rb: RequestBuilder) -> RequestBuilder {
        let rb = crate::opencode::told(rb, &self.base, self.conversation.as_deref());
        match &self.key {
            Some(k) => rb.bearer_auth(k),
            None => rb,
        }
    }

    /// This client for the chat `req`, whose body is `body`.
    fn in_conversation(&self, req: &Request, body: &Value) -> Self {
        let session = req.session.as_deref();
        Self {
            conversation: crate::opencode::conversation(&self.base, session, &body.to_string()),
            ..self.clone()
        }
    }

    /// Ask the model. Events arrive on the channel as they happen; dropping
    /// the receiver cancels the call. The last event is `Done` or `Error`.
    pub fn chat(&self, req: &Request) -> mpsc::Receiver<Event> {
        let (tx, rx) = mpsc::channel(64);
        let mut body = chat_body(req);
        let this = self.in_conversation(req, &body);
        if let Some(map) = body.as_object_mut() {
            if refused_in(&NO_REASONING, &self.base, &req.model) {
                map.remove("reasoning_effort");
            }
            if refused_in(&NO_CACHE_KEY, &self.base, &req.model) {
                map.remove("prompt_cache_key");
            }
        }
        // Every call is capped (#686); what this service takes is remembered.
        let n = req.max_tokens.unwrap_or_else(|| output_cap(&req.model));
        let known = cap::recall(&self.base, &req.model);
        cap::apply(&mut body, known.map_or(Cap::Max(n), |c| c.with_limit(n)));
        let model = req.model.clone();
        tokio::spawn(async move { this.run(body, model, tx).await });
        rx
    }

    /// Drop an optional parameter the service refused before any output arrived.
    fn adapt_refusal(&self, body: &mut Value, model: &str, f: &Failure) -> bool {
        if f.names_reasoning
            && let Some(map) = body.as_object_mut()
            && map.remove("reasoning_effort").is_some()
        {
            remember_in(&NO_REASONING, &self.base, model);
            return true;
        }
        if f.names_cache_key
            && let Some(map) = body.as_object_mut()
            && map.remove("prompt_cache_key").is_some()
        {
            remember_in(&NO_CACHE_KEY, &self.base, model);
            return true;
        }
        if f.names_cap {
            let was = cap::current(body);
            if was != Cap::Off {
                let now = cap::next(was, &f.said);
                cap::apply(body, now);
                cap::remember(&self.base, model, now);
                return true;
            }
        }
        false
    }

    async fn run(&self, mut body: Value, model: String, tx: mpsc::Sender<Event>) {
        let mut sent = false;
        let mut retry = 0;
        loop {
            let Err(f) = self.attempt(&body, &tx, &mut sent).await else {
                return;
            };
            if !sent && self.adapt_refusal(&mut body, &model, &f) {
                continue;
            }
            let again = f.err.kind.retried_in_chat() && !sent && retry < MAX_RETRIES;
            if !again || tx.is_closed() {
                let _ = tx.send(Event::error(f.err)).await;
                return;
            }
            tokio::time::sleep(self.backoff.delay(retry, f.retry_after)).await;
            retry += 1;
        }
    }

    /// One try. `Ok` also covers a listener that went away.
    async fn attempt(
        &self,
        body: &Value,
        tx: &mpsc::Sender<Event>,
        sent: &mut bool,
    ) -> Result<(), Failure> {
        let start = Instant::now();
        let rb = self
            .with_auth(self.http.post(format!("{}/chat/completions", self.base)))
            .json(body);
        let mut resp = send_ok(rb, self.timeouts.first_token).await?;
        let (mut lines, mut parser) = (Lines::default(), Parser::default());
        loop {
            let wait = if *sent {
                self.timeouts.idle
            } else {
                self.timeouts.first_token.saturating_sub(start.elapsed())
            };
            let Some(chunk) = next_chunk(&mut resp, wait).await? else {
                // Closed without `[DONE]`: fine only if the model said it was finished.
                return if parser.has_finish() {
                    send_all(parser.finish(), tx).await
                } else {
                    Err(ProviderError::new(ErrorKind::Temporary).into())
                };
            };
            for data in lines.push(chunk.as_ref()) {
                match parser.feed(&data)? {
                    Step::End => return send_all(parser.finish(), tx).await,
                    Step::Events(events) => {
                        for e in events {
                            *sent |= e.is_output();
                            if tx.send(e).await.is_err() {
                                return Ok(());
                            }
                        }
                    }
                }
            }
        }
    }

    /// The model ids the service offers (`GET {base}/models`).
    pub async fn list_models(&self) -> Result<Vec<String>, ProviderError> {
        list_with_retries(self.backoff, || self.fetch_models()).await
    }

    async fn fetch_models(&self) -> Result<Vec<String>, Failure> {
        let rb = self.with_auth(self.http.get(format!("{}/models", self.base)));
        let body = get_json(rb, self.timeouts.first_token).await?;
        let list = body["data"].as_array().or_else(|| body.as_array());
        let mut ids: Vec<String> = list
            .into_iter()
            .flatten()
            .filter_map(|m| m["id"].as_str().or_else(|| m.as_str()))
            .map(str::to_owned)
            .collect();
        ids.sort();
        ids.dedup();
        Ok(ids)
    }
}

#[cfg(test)]
mod body_tests {
    use super::chat_body;
    use crate::types::{Message, Part, Request, Role};

    #[test]
    fn openai_image_part_is_data_url() {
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
        let b = chat_body(&r);
        let c = &b["messages"][0]["content"];
        assert_eq!(c[0]["text"], "看這張");
        assert_eq!(c[1]["image_url"]["url"], "data:image/png;base64,Zm9v");
        let plain = chat_body(&Request::ask("m", "嗨"));
        assert_eq!(plain["messages"][0]["content"], "嗨");
    }
}
