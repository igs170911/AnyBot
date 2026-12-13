//! End-to-end HTTP tests for R-D manual reconcile flow (INV-op-5).

use anybot_store::NewEvent;
use axum::http::StatusCode;
use serde_json::json;

use crate::test_support::Client;

async fn setup_thread(name: &str) -> (Client, i64, i64) {
    let mut c = Client::fresh(name);
    c.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    let bot = c.post("/api/bots", json!({"name": "Op Bot"})).await.json["id"]
        .as_i64()
        .unwrap();
    let thread = c.get(&format!("/api/bots/{bot}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    (c, bot, thread)
}

// INV-op-5
#[tokio::test]
async fn unresolved_operation_can_be_listed_and_reconciled_manually() {
    let (mut c, bot, thread) = setup_thread("ops-reconcile").await;
    for (kind, body) in [
        (
            "tool.call",
            json!({"id": "op-1", "name": "edit_file", "args": {"path": "a.txt"}}),
        ),
        ("tool.started", json!({"id": "op-1"})),
    ] {
        let mut ev = NewEvent::new(kind, "bot", body.to_string());
        ev.bot_id = Some(bot);
        ev.thread_id = Some(thread);
        ev.turn_id = Some(1);
        c.db.append(ev).await.unwrap();
    }

    let list_url = format!("/api/threads/{thread}/ops/unresolved");
    let rec_url = format!("/api/threads/{thread}/ops/reconcile");

    let listed = c.get(&list_url).await;
    assert_eq!(listed.status, StatusCode::OK);
    assert_eq!(listed.json["unresolved"].as_array().unwrap().len(), 1);
    assert_eq!(listed.json["unresolved"][0]["id"], "op-1");

    // Bad resolution rejected
    let bad = c
        .post(&rec_url, json!({"id": "op-1", "resolution": "maybe"}))
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);

    // Valid reconcile clears the unresolved list
    let ok = c
        .post(
            &rec_url,
            json!({"id": "op-1", "resolution": "not_run", "note": "verified file unchanged"}),
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK);
    assert_eq!(ok.json["resolution"], "not_run");

    let after = c.get(&list_url).await;
    assert_eq!(after.json["unresolved"].as_array().unwrap().len(), 0);

    // Reconciling again returns 404
    let again = c
        .post(&rec_url, json!({"id": "op-1", "resolution": "observed"}))
        .await;
    assert_eq!(again.status, StatusCode::NOT_FOUND);
}
