//! Tests of OpenAI `prompt_cache_key` derivation and refusal backoff.

use std::time::Duration;

use serde_json::Value;
use tokio::sync::mpsc::Receiver;

use super::cache_key;
use crate::test_support::{Fake, Reply};
use crate::*;

const STREAM: &str = include_str!("../../tests/fixtures/chat_stream.sse");

fn client(base: &str) -> OpenAi {
    let timeouts = Timeouts {
        connect: Duration::from_secs(2),
        first_token: Duration::from_secs(5),
        idle: Duration::from_secs(5),
    };
    OpenAi::new(base, None, timeouts, Backoff::instant()).unwrap()
}

async fn collect(mut rx: Receiver<Event>) -> Vec<Event> {
    let mut out = Vec::new();
    while let Some(e) = rx.recv().await {
        out.push(e);
    }
    out
}

fn sent_body(fake: &Fake, i: usize) -> Value {
    let raw = fake.requests.lock().unwrap()[i].clone();
    serde_json::from_str(raw.split("\r\n\r\n").nth(1).unwrap_or("{}")).unwrap_or(Value::Null)
}

#[test]
fn cache_key_is_ascii_stable_and_bounded_to_64_chars() {
    assert_eq!(cache_key(""), None);
    assert_eq!(cache_key("   "), None);
    assert_eq!(cache_key("42").as_deref(), Some("anybot-s-42"));
    assert_eq!(cache_key("42-7").as_deref(), Some("anybot-s-42-7"));
    let long = "a".repeat(80);
    let k1 = cache_key(&long).unwrap();
    let k2 = cache_key(&long).unwrap();
    assert_eq!(k1, k2);
    assert!(k1.len() <= 64 && k1.is_ascii());
    let unicode = cache_key("對話-123").unwrap();
    assert!(unicode.starts_with("anybot-s-") && unicode.len() <= 64 && unicode.is_ascii());
}

#[tokio::test]
async fn session_sets_prompt_cache_key_and_missing_session_omits_it() {
    let fake = Fake::start(vec![
        Reply::sse_in_pieces(STREAM.as_bytes(), 64),
        Reply::sse_in_pieces(STREAM.as_bytes(), 64),
    ])
    .await;
    let c = client(&fake.base);
    let mut with_session = Request::ask("gpt-cache-test", "嗨");
    with_session.session = Some("42-3".into());
    collect(c.chat(&with_session)).await;
    assert_eq!(sent_body(&fake, 0)["prompt_cache_key"], "anybot-s-42-3");

    collect(c.chat(&Request::ask("gpt-cache-test", "嗨"))).await;
    assert!(sent_body(&fake, 1).get("prompt_cache_key").is_none());
}

#[tokio::test]
async fn service_refusing_prompt_cache_key_is_retried_without_it_and_remembered() {
    let refusal = r#"{"error":{"message":"Unknown parameter: 'prompt_cache_key'.","type":"invalid_request_error","param":"prompt_cache_key","code":"unknown_parameter"}}"#;
    let fake = Fake::start(vec![
        Reply::status(400, refusal),
        Reply::sse_in_pieces(STREAM.as_bytes(), 64),
        Reply::sse_in_pieces(STREAM.as_bytes(), 64),
        Reply::sse_in_pieces(STREAM.as_bytes(), 64),
    ])
    .await;
    let c = client(&fake.base);
    let mut req = Request::ask("strict-model", "嗨");
    req.session = Some("99".into());
    let events = collect(c.chat(&req)).await;
    assert!(
        matches!(events.last(), Some(Event::Done { .. })),
        "{events:?}"
    );
    assert_eq!(fake.hits(), 2, "refusal does not burn a retry");
    assert_eq!(sent_body(&fake, 0)["prompt_cache_key"], "anybot-s-99");
    assert!(sent_body(&fake, 1).get("prompt_cache_key").is_none());

    // Remembered: the next request for the same (base, model) omits it up front.
    collect(c.chat(&req)).await;
    assert!(sent_body(&fake, 2).get("prompt_cache_key").is_none());

    // Another model on the same service still receives prompt_cache_key.
    let mut other = Request::ask("other-cache-model", "嗨");
    other.session = Some("99".into());
    collect(c.chat(&other)).await;
    assert_eq!(sent_body(&fake, 3)["prompt_cache_key"], "anybot-s-99");
}

// INV-provider-4
#[test]
fn a_chat_with_opencode_goes_out_with_its_conversation() {
    let mut req = Request::ask("deepseek-v4.1-flash", "嗨");
    req.session = Some("2".into());
    let c = client("https://opencode.ai/inference/go/openai/v1");
    let of_chat = c.in_conversation(&req, &Value::Null);
    let rb = of_chat.with_auth(of_chat.http.post("https://opencode.ai/"));
    assert_eq!(
        rb.build().unwrap().headers()["x-opencode-session"],
        "anybot-s-2"
    );
}
