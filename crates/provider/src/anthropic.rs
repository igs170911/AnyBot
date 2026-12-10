//! The adapter for services that speak the Anthropic Messages protocol.

mod request;
mod sse;

#[cfg(test)]
mod bug_props_tests;
#[cfg(test)]
mod tests;

use std::time::Instant;

use reqwest::RequestBuilder;
use serde_json::Value;
use tokio::sync::mpsc;
use tokio::time::timeout;

use crate::error::{ErrorKind, ProviderError};
use crate::http::{Failure, http_failure, transport};
use crate::lines::Lines;
use crate::retry::{Backoff, MAX_RETRIES};
use crate::timeouts::Timeouts;
use crate::types::{Event, Request};
use sse::Parser;

/// The protocol version header every call carries.
const VERSION: &str = "2023-06-01";

/// One Anthropic service. Cheap to clone.
#[derive(Clone)]
pub struct Anthropic {
    base: String,
    key: Option<String>,
    http: reqwest::Client,
    timeouts: Timeouts,
    backoff: Backoff,
}

impl std::fmt::Debug for Anthropic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Anthropic")
            .field("base", &self.base)
            .field("key", &self.key.as_ref().map(|_| "set"))
            .finish_non_exhaustive()
    }
}

impl Anthropic {
    /// A client for `base_url` (e.g. `https://api.anthropic.com`; the
    /// `/v1/...` paths are added here, a trailing `/v1` is dropped).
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
            base: base_url
                .trim_end_matches('/')
                .trim_end_matches("/v1")
                .to_owned(),
            key: api_key,
            http,
            timeouts,
            backoff,
        })
    }

    fn with_headers(&self, rb: RequestBuilder) -> RequestBuilder {
        let rb = rb.header("anthropic-version", VERSION);
        match &self.key {
            Some(k) => rb.header("x-api-key", k),
            None => rb,
        }
    }

    /// Ask the model. Events arrive on the channel as they happen; dropping
    /// the receiver cancels the call. The last event is `Done` or `Error`.
    pub fn chat(&self, req: &Request) -> mpsc::Receiver<Event> {
        let (tx, rx) = mpsc::channel(64);
        let this = self.clone();
        let body = request::body(req);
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
            .with_headers(self.http.post(format!("{}/v1/messages", self.base)))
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
                // Closed without `message_stop`: fine only if a stop reason came.
                if !parser.has_stop() {
                    return Err(ProviderError::new(ErrorKind::Temporary).into());
                }
                return Self::send_all(parser.finish(), tx).await;
            };
            for data in lines.push(&chunk) {
                let (events, ended) = parser.feed(&data)?;
                for e in events {
                    *sent |= e.is_output();
                    if tx.send(e).await.is_err() {
                        return Ok(());
                    }
                }
                if ended {
                    return Self::send_all(parser.finish(), tx).await;
                }
            }
        }
    }

    async fn send_all(events: Vec<Event>, tx: &mpsc::Sender<Event>) -> Result<(), Failure> {
        for e in events {
            if tx.send(e).await.is_err() {
                break;
            }
        }
        Ok(())
    }

    /// The model ids the service offers (`GET {base}/v1/models`).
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
        let rb = self.with_headers(self.http.get(format!("{}/v1/models?limit=1000", self.base)));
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
        let mut ids: Vec<String> = body["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m["id"].as_str())
            .map(str::to_owned)
            .collect();
        ids.sort();
        ids.dedup();
        Ok(ids)
    }
}
