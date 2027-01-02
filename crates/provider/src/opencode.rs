//! OpenCode's own services (Go, Zen) send the calls of one conversation to the same place by an id the client gives
//! with each of them, and refuse a chat without one (12-31: 400 "Request is missing x-opencode-session"); a client is
//! also asked to say what it is (<https://opencode.ai/docs/console/go/#where-can-i-use-it>).

use reqwest::{RequestBuilder, Url, header::USER_AGENT};

use crate::openai::cache_key;

const SESSION: &str = "x-opencode-session";
const AGENT: &str = concat!("AnyBot/", env!("CARGO_PKG_VERSION"));

/// Whether `base` is an address of OpenCode's.
fn is_theirs(base: &str) -> bool {
    let host = Url::parse(base).ok();
    let host = host.as_ref().and_then(Url::host_str).unwrap_or_default();
    host == "opencode.ai" || host.ends_with(".opencode.ai")
}

/// The id of the conversation a chat with the service at `base` belongs to; `None` for every other service. A question
/// asked on its own (a title, a summary) is a conversation of its own, told by its `body`.
pub(crate) fn conversation(base: &str, session: Option<&str>, body: &str) -> Option<String> {
    is_theirs(base)
        .then(|| session.and_then(cache_key).or_else(|| cache_key(body)))
        .flatten()
}

/// `rb` to the service at `base` with what OpenCode asks for; as it was for every other service.
pub(crate) fn told(rb: RequestBuilder, base: &str, conversation: Option<&str>) -> RequestBuilder {
    if !is_theirs(base) {
        return rb;
    }
    let rb = rb.header(USER_AGENT, AGENT);
    match conversation {
        Some(id) => rb.header(SESSION, id),
        None => rb,
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const GO: &str = "https://opencode.ai/inference/go/openai/v1";

    /// The headers a chat with `base` goes out with: the conversation and the client.
    fn sent(base: &str, session: Option<&str>, body: &str) -> (Option<String>, Option<String>) {
        let rb = reqwest::Client::new().post(format!("{base}/chat/completions"));
        let id = conversation(base, session, body);
        let req = told(rb, base, id.as_deref()).build().unwrap();
        let of = |k: &str| Some(req.headers().get(k)?.to_str().unwrap().to_owned());
        (of(SESSION), of("user-agent"))
    }

    proptest! {
        // INV-provider-4
        #[test]
        fn every_chat_with_opencode_names_its_conversation_and_no_other_service_is_told(
            session in proptest::option::of("[0-9]{1,6}(-[0-9]{1,4})?|\\PC{0,80}"),
            first in "\\PC{1,40}", second in "\\PC{1,40}",
        ) {
            let named = |body: &str| sent(GO, session.as_deref(), body);
            let (id, agent) = named(&first);
            let id = id.unwrap_or_default();
            prop_assert!(!id.is_empty() && id.len() <= 64 && id.is_ascii(), "{id:?}");
            prop_assert!(agent.is_some_and(|a| a.starts_with("AnyBot/")));
            // all calls of a conversation have the same one, whatever they say
            if session.as_deref().is_some_and(|s| !s.trim().is_empty()) {
                prop_assert_eq!(named(&second).0, Some(id));
            }
            for other in ["https://api.openai.com/v1", "https://opencode.ai.example.com/v1", "http://127.0.0.1:1234/v1"] {
                prop_assert_eq!(sent(other, session.as_deref(), &first), (None, None));
            }
        }
    }
}
