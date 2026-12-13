//! End-to-end HTTP contract tests for `/api/ag-ui/threads/{id}/events` (M5 U-7, INV-agui-2).

use anybot_store::NewEvent;
use axum::http::StatusCode;
use serde_json::json;

use crate::test_support::Client;

async fn setup_thread(name: &str) -> (Client, i64, i64) {
    let mut c = Client::fresh(name);
    c.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    let bot = c.post("/api/bots", json!({"name": "AG Bot"})).await.json["id"]
        .as_i64()
        .unwrap();
    let thread = c.get(&format!("/api/bots/{bot}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    (c, bot, thread)
}

async fn append_ev(c: &Client, bot: i64, thread: i64, kind: &str, body: serde_json::Value) {
    let mut ev = NewEvent::new(kind, "bot", body.to_string());
    ev.bot_id = Some(bot);
    ev.thread_id = Some(thread);
    ev.turn_id = Some(1);
    c.db.append(ev).await.unwrap();
}

// INV-agui-2
#[tokio::test]
async fn ag_ui_endpoint_maps_canonical_events_and_never_disguises_failed_turn() {
    let (mut c, bot, thread) = setup_thread("ag-ui-contract").await;
    append_ev(&c, bot, thread, "turn.started", json!({"model": "husky"})).await;
    append_ev(
        &c,
        bot,
        thread,
        "tool.call",
        json!({"id": "c1", "name": "read_file", "args": {}}),
    )
    .await;
    append_ev(
        &c,
        bot,
        thread,
        "tool.finished",
        json!({"id": "c1", "name": "read_file", "outcome": "done", "text": "ok", "duration_ms": 5}),
    )
    .await;
    append_ev(
        &c,
        bot,
        thread,
        "turn.ended",
        json!({"reason": "failed", "usage": {}, "steps": 1, "duration_ms": 10}),
    )
    .await;

    let res = c
        .get(&format!("/api/ag-ui/threads/{thread}/events?run_id=r1"))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let events = res.json["events"].as_array().unwrap();
    let types: Vec<&str> = events.iter().filter_map(|e| e["type"].as_str()).collect();
    assert_eq!(
        types,
        vec![
            "RUN_STARTED",
            "TOOL_CALL_START",
            "TOOL_CALL_RESULT",
            "RUN_ERROR"
        ]
    );
    assert_eq!(events[3]["payload"]["code"], "failed");
    assert!(!types.contains(&"RUN_FINISHED"));
}
