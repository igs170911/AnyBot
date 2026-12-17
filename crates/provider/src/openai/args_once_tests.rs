//! A request is never repeated once the service has sent any output, even only argument pieces.

use std::time::Duration;

use crate::test_support::{Fake, Reply};
use crate::*;

fn client(base: &str) -> OpenAi {
    let t = Timeouts {
        connect: Duration::from_secs(2),
        first_token: Duration::from_secs(5),
        idle: Duration::from_secs(5),
    };
    OpenAi::new(base, None, t, Backoff::instant()).unwrap()
}

fn chunk(v: &serde_json::Value) -> String {
    format!("data: {v}\n\n")
}

/// The first piece of a call's arguments, then the connection closes without a finish.
fn cut_after_args_piece() -> Vec<u8> {
    let head = serde_json::json!({"choices": [{"delta": {"tool_calls":
        [{"index": 0, "id": "c0", "function": {"name": "t", "arguments": ""}}]}}]});
    let piece = serde_json::json!({"choices": [{"delta": {"tool_calls":
        [{"index": 0, "function": {"arguments": "{\"a\":"}}]}}]});
    (chunk(&head) + &chunk(&piece)).into_bytes()
}

// INV-provider-2
#[tokio::test]
async fn openai_does_not_ask_again_after_an_arguments_piece() {
    let reply = Reply::ok("text/event-stream", &cut_after_args_piece());
    let fake = Fake::start(vec![reply]).await;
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
