//! A request is never repeated once the service has sent any output, even only argument pieces.

use std::time::Duration;

use crate::test_support::{Fake, Reply};
use crate::*;

fn client(base: &str) -> Anthropic {
    let t = Timeouts {
        connect: Duration::from_secs(2),
        first_token: Duration::from_secs(5),
        idle: Duration::from_secs(5),
    };
    Anthropic::new(base, None, t, Backoff::instant()).unwrap()
}

fn block(kind: &str, v: &serde_json::Value) -> String {
    format!("event: {kind}\ndata: {v}\n\n")
}

// INV-provider-2
#[tokio::test]
async fn anthropic_does_not_ask_again_after_an_arguments_piece() {
    let start = serde_json::json!({"type": "content_block_start", "index": 0,
        "content_block": {"type": "tool_use", "id": "t1", "name": "x"}});
    let piece = serde_json::json!({"type": "content_block_delta", "index": 0,
        "delta": {"type": "input_json_delta", "partial_json": "{\"a\":"}});
    let body = block("content_block_start", &start) + &block("content_block_delta", &piece);
    let fake = Fake::start(vec![Reply::ok("text/event-stream", body.as_bytes())]).await;
    let mut rx = client(&fake.base).chat(&Request::ask("m", "x"));
    let mut events = Vec::new();
    while let Some(e) = rx.recv().await {
        events.push(e);
    }
    assert!(matches!(events.last(), Some(Event::Error { .. })));
    let pieces = events
        .iter()
        .filter(|e| matches!(e, Event::ToolArgsDelta { .. }))
        .count();
    assert_eq!(
        pieces, 1,
        "the pieces of a second try never follow the first"
    );
    assert_eq!(fake.hits(), 1);
}
