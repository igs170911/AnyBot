//! What the HTTP adapters share: a failed attempt, transport errors, error bodies.

use std::time::Duration;

use reqwest::Response;
use serde_json::Value;

use crate::error::{ErrorKind, ProviderError};
use crate::openai::cap::names_cap;

/// A failed attempt, with the server's wish for when to come back.
pub(crate) struct Failure {
    pub(crate) err: ProviderError,
    pub(crate) retry_after: Option<Duration>,
    /// The service refused the request and named `reasoning_effort` as the
    /// problem (in `error.param` or its message).
    pub(crate) names_reasoning: bool,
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
        .and_then(ErrorKind::from_api_code);
    let mut err = ProviderError::http(
        coded.unwrap_or_else(|| ErrorKind::from_status(status)),
        status,
    );
    // OpenAI puts {"error":{"message":…}}; xAI puts {"code":…,"error":"…"} with the words as the string itself
    let message = e["message"].as_str().or_else(|| e.as_str());
    if let Some(said) = message.map(str::trim).filter(|m| !m.is_empty()) {
        let said: String = said.chars().take(300).collect();
        err.message =
            anybot_core::coded("provider_said", &[("what", &err.message), ("said", &said)]);
    }
    let names_reasoning = matches!(status, 400 | 422)
        && (e["param"].as_str() == Some("reasoning_effort")
            || message.is_some_and(|m| {
                let m = m.to_ascii_lowercase();
                m.contains("reasoning_effort") || m.contains("reasoningeffort")
            }));
    let names_cap = matches!(status, 400 | 422) && names_cap(e["param"].as_str(), message);
    Failure {
        err,
        retry_after,
        names_reasoning,
        names_cap,
        said: message.unwrap_or_default().to_owned(),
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
        assert!(!f.names_reasoning && !f.names_cap && f.said.is_empty());
    }

    #[test]
    fn the_cap_is_named_by_param_or_by_words() {
        assert!(names_cap(Some("max_tokens"), None));
        assert!(names_cap(None, Some("Use 'max_completion_tokens' instead")));
        assert!(!names_cap(Some("reasoning_effort"), Some("nope")));
    }
}
