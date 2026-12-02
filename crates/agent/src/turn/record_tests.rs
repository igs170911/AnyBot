//! Tests of the events a turn writes about itself.

use anybot_provider::ErrorKind;
use serde_json::Value;

use crate::SendMode;
use crate::test_support::{Setup, Step, setup, wait_for, wait_idle};

async fn ended(s: &Setup) -> Value {
    let all = s.db.thread_history(s.thread).await.unwrap();
    let e = all.iter().rfind(|e| e.data.kind == "turn.ended").unwrap();
    serde_json::from_str(&e.data.body).unwrap()
}

async fn ask(s: &Setup) {
    s.agent
        .send(s.thread, "c1".into(), "嗨".into(), SendMode::Queue)
        .await
        .unwrap();
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    wait_idle(s).await;
}

#[tokio::test]
async fn a_finished_turn_records_model_steps_and_usage() {
    let s = setup("record-done", 1).await;
    s.fake
        .script(1, vec![Step::Text("好"), Step::Usage(5, 2), Step::Done]);
    ask(&s).await;
    let b = ended(&s).await;
    assert_eq!(b["reason"], "done");
    assert_eq!(b["provider_id"], 1);
    assert!(b["model"].is_string());
    assert!(b["steps"].as_u64().unwrap() >= 1);
    assert_eq!(b["usage"]["input"], 5);
}

#[tokio::test]
async fn a_failed_turn_records_the_error_kind() {
    let s = setup("record-failed", 1).await;
    s.fake.script(1, vec![Step::Fail(ErrorKind::Other)]);
    ask(&s).await;
    let b = ended(&s).await;
    assert_eq!(b["reason"], "failed");
    assert!(b["error_kind"].is_string());
    assert!(b["message"].is_string());
}
