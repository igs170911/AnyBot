//! What a log line may hold: ids and short words, never text or secrets.

use anybot_store::NewEvent;
use serde_json::json;

use super::*;
use crate::test_support::temp_db;

async fn event(kind: &str, body: serde_json::Value) -> Event {
    let db = temp_db("trace-line");
    let mut e = NewEvent::new(kind, "bot", body.to_string());
    e.thread_id = Some(7);
    e.turn_id = Some(3);
    e.step = Some(2);
    let seq = db.append(e).await.unwrap();
    db.read_since(seq - 1, 1).await.unwrap().remove(0)
}

// NFR-sys-25
#[tokio::test]
async fn a_turn_line_names_the_ids_and_the_tool_but_not_its_arguments() {
    let call =
        json!({ "name": "shell", "args": { "command": "echo ghp_secret", "note": "hello" } });
    let line = turn_line(&event("tool.call", call).await).unwrap();
    assert!(line.starts_with("turn thread=7 turn=3 step=2 seq="));
    assert!(line.ends_with("event=tool.call name=shell"));
    assert!(!line.contains("ghp_secret") && !line.contains("hello"));
    let end = turn_line(&event("turn.ended", json!({ "reason": "failed" })).await).unwrap();
    assert!(end.ends_with("reason=failed"));
}

#[tokio::test]
async fn odd_words_and_other_events_are_left_out() {
    let weird = json!({ "name": "a b\nc" });
    let line = turn_line(&event("tool.call", weird).await).unwrap();
    assert!(!line.contains("name="));
    assert!(turn_line(&event("chat.user", json!({ "text": "hi" })).await).is_none());
    assert!(turn_line(&event("text.delta", json!({})).await).is_none());
}
