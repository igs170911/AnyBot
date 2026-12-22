//! What the HTTP adapters share: a failed attempt, transport errors, error bodies.

use std::future::Future;
use std::time::Duration;

use reqwest::{RequestBuilder, Response};
use serde_json::Value;
use tokio::sync::mpsc;
use tokio::time::timeout;

use crate::error::{ErrorKind, ProviderError};
use crate::openai::cap::names_cap;
use crate::retry::{Backoff, MAX_RETRIES};
use crate::timeouts::Timeouts;
use crate::types::Event;

/// A failed attempt, with the server's wish for when to come back.
pub(crate) struct Failure {
    pub(crate) err: ProviderError,
    pub(crate) retry_after: Option<Duration>,
    /// The service refused the request and named `reasoning_effort` as the
    /// problem (in `error.param` or its message).
    pub(crate) names_reasoning: bool,
    /// The service refused the request and named `prompt_cache_key`.
    pub(crate) names_cache_key: bool,
    /// The same for the output cap (`max_tokens`, `max_completion_tokens`).
    pub(crate) names_cap: bool,
    /// What the service said, for reading numbers out of a limit error.
    pub(crate) said: String,
}

impl From<ProviderError> for Failure {
    fn from(err: ProviderError) -> Self {
        Self {
            err,
            retry_after: None,
            names_reasoning: false,
            names_cache_key: false,
            names_cap: false,
            said: String::new(),
        }
    }
}

/// A transport failure: no connection, or anything else on the way.
pub(crate) fn transport(e: &reqwest::Error) -> ProviderError {
    if e.is_connect() {
        ProviderError::new(ErrorKind::Unreachable)
    } else {
        ProviderError::new(ErrorKind::Temporary)
    }
}

/// Whether the error `e` is Anthropic's for a prompt larger than the model's window. It has no code of its own: the
/// docs give it as a 400 `invalid_request_error` with these words, on every model.
fn prompt_too_long(status: u16, e: &Value) -> bool {
    status == 400
        && e["type"].as_str() == Some("invalid_request_error")
        && e["message"]
            .as_str()
            .is_some_and(|m| m.to_ascii_lowercase().contains("prompt is too long"))
}

/// Turn a non-success response into a failure, using the structured error
/// code when the body has one, else the status.
pub(crate) async fn http_failure(resp: Response) -> Failure {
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
        .and_then(ErrorKind::from_api_code)
        .or_else(|| prompt_too_long(status, e).then_some(ErrorKind::ContextTooLong));
    let mut err = ProviderError::http(
        coded.unwrap_or_else(|| ErrorKind::from_status(status)),
        status,
    );
    // OpenAI puts {"error":{"message":…}}; xAI puts {"code":…,"error":"…"} with the words as the string itself
    let message = e["message"].as_str().or_else(|| e.as_str());
    if let Some(said) = message.map(str::trim).filter(|m| !m.is_empty()) {
        err.message = said_by_service(&err.message, said);
    }
    let names_reasoning = matches!(status, 400 | 422)
        && (e["param"].as_str() == Some("reasoning_effort")
            || message.is_some_and(|m| {
                let m = m.to_ascii_lowercase();
                m.contains("reasoning_effort") || m.contains("reasoningeffort")
            }));
    let names_cache_key = matches!(status, 400 | 422)
        && (e["param"].as_str() == Some("prompt_cache_key")
            || message.is_some_and(|m| {
                let m = m.to_ascii_lowercase();
                m.contains("prompt_cache_key") || m.contains("promptcachekey")
            }));
    let names_cap = matches!(status, 400 | 422) && names_cap(e["param"].as_str(), message);
    Failure {
        err,
        retry_after,
        names_reasoning,
        names_cache_key,
        names_cap,
        said: message.unwrap_or_default().to_owned(),
    }
}

/// A client that gives up connecting after `timeouts.connect`.
pub(crate) fn client(timeouts: &Timeouts) -> Result<reqwest::Client, ProviderError> {
    reqwest::Client::builder()
        .connect_timeout(timeouts.connect)
        .build()
        .map_err(|_| ProviderError::new(ErrorKind::Other))
}

/// Send `rb` and wait `wait` for the answer's head; a status that is not a success is a failure.
pub(crate) async fn send_ok(rb: RequestBuilder, wait: Duration) -> Result<Response, Failure> {
    let resp = match timeout(wait, rb.send()).await {
        Err(_) => return Err(ProviderError::new(ErrorKind::Temporary).into()),
        Ok(Err(e)) => return Err(transport(&e).into()),
        Ok(Ok(r)) => r,
    };
    if !resp.status().is_success() {
        return Err(http_failure(resp).await);
    }
    Ok(resp)
}

/// The message `what` with the start of what the service itself said.
pub(crate) fn said_by_service(what: &str, said: &str) -> String {
    let said: String = said.trim().chars().take(300).collect();
    anybot_core::coded("provider_said", &[("what", what), ("said", &said)])
}

/// The next piece of the body within `wait`; `None` when the body has ended.
pub(crate) async fn next_chunk(
    resp: &mut Response,
    wait: Duration,
) -> Result<Option<impl AsRef<[u8]>>, Failure> {
    match timeout(wait, resp.chunk()).await {
        Err(_) => Err(ProviderError::new(ErrorKind::Temporary).into()),
        Ok(Err(e)) => Err(transport(&e).into()),
        Ok(Ok(c)) => Ok(c),
    }
}

/// `GET` the JSON body of `rb`, waiting `wait` for the head.
pub(crate) async fn get_json(rb: RequestBuilder, wait: Duration) -> Result<Value, Failure> {
    send_ok(rb, wait)
        .await?
        .json()
        .await
        .map_err(|_| ProviderError::new(ErrorKind::Other).into())
}

/// Send every event to the listener; stops quietly when it went away.
pub(crate) async fn send_all(events: Vec<Event>, tx: &mpsc::Sender<Event>) -> Result<(), Failure> {
    for e in events {
        if tx.send(e).await.is_err() {
            break;
        }
    }
    Ok(())
}

/// The model list from `fetch`, trying again after a temporary failure.
pub(crate) async fn list_with_retries<F, Fut>(
    backoff: Backoff,
    mut fetch: F,
) -> Result<Vec<String>, ProviderError>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<Vec<String>, Failure>>,
{
    let mut retry = 0;
    loop {
        match fetch().await {
            Ok(v) => return Ok(v),
            Err(f) if f.err.kind == ErrorKind::Temporary && retry < MAX_RETRIES => {
                tokio::time::sleep(backoff.delay(retry, f.retry_after)).await;
                retry += 1;
            }
            Err(f) => return Err(f.err),
        }
    }
}

#[cfg(test)]
mod bug_props_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_from_an_error_names_nothing() {
        let f = Failure::from(ProviderError::new(ErrorKind::Temporary));
        assert!(!f.names_reasoning && !f.names_cache_key && !f.names_cap && f.said.is_empty());
    }

    #[test]
    fn the_cap_is_named_by_param_or_by_words() {
        assert!(names_cap(Some("max_tokens"), None));
        assert!(names_cap(None, Some("Use 'max_completion_tokens' instead")));
        assert!(!names_cap(Some("reasoning_effort"), Some("nope")));
    }
}
