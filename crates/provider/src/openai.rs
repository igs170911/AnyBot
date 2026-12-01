//! The adapter for services that speak the OpenAI chat protocol.

mod sse;

#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use reqwest::{RequestBuilder, Response};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::timeout;

use crate::error::{ErrorKind, ProviderError};
use crate::retry::{Backoff, MAX_RETRIES};
use crate::timeouts::Timeouts;
use crate::types::{Event, Part, Request, Role, Thinking};
use sse::{Lines, Parser, Step};

/// A failed attempt, with the server's wish for when to come back.
struct Failure {
    err: ProviderError,
    retry_after: Option<Duration>,
}

impl From<ProviderError> for Failure {
    fn from(err: ProviderError) -> Self {
        Self {
            err,
            retry_after: None,
        }
    }
}

/// One OpenAI-compatible service. Cheap to clone.
#[derive(Debug, Clone)]
pub struct OpenAi {
    base: String,
    key: Option<String>,
    http: reqwest::Client,
    timeouts: Timeouts,
    backoff: Backoff,
}

fn transport(e: &reqwest::Error) -> ProviderError {
    if e.is_connect() {
        ProviderError::new(ErrorKind::Unreachable)
    } else {
        ProviderError::new(ErrorKind::Temporary)
    }
}

fn role(r: Role) -> &'static str {
    match r {
        Role::System => "system",
        Role::User => "user",
        Role::Assistant => "assistant",
    }
}

fn effort(t: Thinking) -> Option<&'static str> {
    match t {
        Thinking::Auto => None,
        Thinking::Fast => Some("low"),
        Thinking::Balanced => Some("medium"),
        Thinking::Deep => Some("high"),
    }
}

/// The JSON body of a streaming chat request.
fn chat_body(req: &Request) -> Value {
    let messages: Vec<Value> = req
        .messages
        .iter()
        .map(|m| {
            let text: String = m
                .content
                .iter()
                .map(|Part::Text(t)| t.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            json!({ "role": role(m.role), "content": text })
        })
        .collect();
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
        if let Some(n) = req.max_tokens {
            map.insert("max_tokens".into(), json!(n));
        }
    }
    body
}

/// Turn a non-success response into a failure, using the structured error
/// code when the body has one, else the status.
async fn http_failure(resp: Response) -> Failure {
    let status = resp.status().as_u16();
    let retry_after = resp
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(Duration::from_secs);
    let body: Value = resp.json().await.unwrap_or(Value::Null);
    let e = &body["error"];
    let coded = e["code"]
        .as_str()
        .or_else(|| e["type"].as_str())
        .and_then(ErrorKind::from_api_code);
    Failure {
        err: ProviderError::http(
            coded.unwrap_or_else(|| ErrorKind::from_status(status)),
            status,
        ),
        retry_after,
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
        let http = reqwest::Client::builder()
            .connect_timeout(timeouts.connect)
            .build()
            .map_err(|_| ProviderError::new(ErrorKind::Other))?;
        Ok(Self {
            base: base_url.trim_end_matches('/').to_owned(),
            key: api_key,
            http,
            timeouts,
            backoff,
        })
    }

    fn with_auth(&self, rb: RequestBuilder) -> RequestBuilder {
        match &self.key {
            Some(k) => rb.bearer_auth(k),
            None => rb,
        }
    }

    /// Ask the model. Events arrive on the channel as they happen; dropping
    /// the receiver cancels the call. The last event is `Done` or `Error`.
    pub fn chat(&self, req: &Request) -> mpsc::Receiver<Event> {
        let (tx, rx) = mpsc::channel(64);
        let this = self.clone();
        let body = chat_body(req);
        tokio::spawn(async move { this.run(body, tx).await });
        rx
    }

    async fn run(&self, body: Value, tx: mpsc::Sender<Event>) {
        let mut sent = false;
        let mut retry = 0;
        loop {
            let Err(f) = self.attempt(&body, &tx, &mut sent).await else {
                return;
            };
            let again = f.err.kind == ErrorKind::Temporary && !sent && retry < MAX_RETRIES;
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
        let mut resp = match timeout(self.timeouts.first_token, rb.send()).await {
            Err(_) => return Err(ProviderError::new(ErrorKind::Temporary).into()),
            Ok(Err(e)) => return Err(transport(&e).into()),
            Ok(Ok(r)) => r,
        };
        if !resp.status().is_success() {
            return Err(http_failure(resp).await);
        }
        let (mut lines, mut parser) = (Lines::default(), Parser::default());
        loop {
            let wait = if *sent {
                self.timeouts.idle
            } else {
                self.timeouts.first_token.saturating_sub(start.elapsed())
            };
            let chunk = match timeout(wait, resp.chunk()).await {
                Err(_) => return Err(ProviderError::new(ErrorKind::Temporary).into()),
                Ok(Err(e)) => return Err(transport(&e).into()),
                Ok(Ok(c)) => c,
            };
            let Some(chunk) = chunk else {
                // Closed without `[DONE]`: fine only if the model said it was finished.
                return if parser.has_finish() {
                    Self::finish(&mut parser, tx).await
                } else {
                    Err(ProviderError::new(ErrorKind::Temporary).into())
                };
            };
            for data in lines.push(&chunk) {
                match parser.feed(&data)? {
                    Step::End => return Self::finish(&mut parser, tx).await,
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

    async fn finish(parser: &mut Parser, tx: &mpsc::Sender<Event>) -> Result<(), Failure> {
        for e in parser.finish() {
            if tx.send(e).await.is_err() {
                break;
            }
        }
        Ok(())
    }

    /// The model ids the service offers (`GET {base}/models`).
    pub async fn list_models(&self) -> Result<Vec<String>, ProviderError> {
        let mut retry = 0;
        loop {
            match self.fetch_models().await {
                Ok(v) => return Ok(v),
                Err(f) if f.err.kind == ErrorKind::Temporary && retry < MAX_RETRIES => {
                    tokio::time::sleep(self.backoff.delay(retry, f.retry_after)).await;
                    retry += 1;
                }
                Err(f) => return Err(f.err),
            }
        }
    }

    async fn fetch_models(&self) -> Result<Vec<String>, Failure> {
        let rb = self.with_auth(self.http.get(format!("{}/models", self.base)));
        let resp = match timeout(self.timeouts.first_token, rb.send()).await {
            Err(_) => return Err(ProviderError::new(ErrorKind::Temporary).into()),
            Ok(Err(e)) => return Err(transport(&e).into()),
            Ok(Ok(r)) => r,
        };
        if !resp.status().is_success() {
            return Err(http_failure(resp).await);
        }
        let body: Value = resp
            .json()
            .await
            .map_err(|_| ProviderError::new(ErrorKind::Other))?;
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
