//! A database an earlier version wrote still opens and shows its conversations when it holds
//! events of kinds this version no longer writes.

use anybot_store::NewEvent;
use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::test_support::Client;

/// Kinds that were removed, with a body as they were written: those of the native UI surface
/// and of the import of the old version's data.
fn removed_kinds() -> Vec<(&'static str, Value)> {
    let spec = json!({ "schema_version": 1, "surface_id": "s", "revision": 1, "root": "r",
        "fallback_text": "A 120", "nodes": [{ "id": "r", "type": "text" }] });
    vec![
        (
            "presentation.decided",
            json!({ "eligible": true, "kind": "table", "reason": "rows", "mode": "auto" }),
        ),
        (
            "ui.surface.created",
            json!({ "surface_id": "s", "revision": 1, "spec": spec }),
        ),
        (
            "ui.surface.updated",
            json!({ "surface_id": "s", "revision": 2, "base_revision": 1, "spec": spec }),
        ),
        (
            "presentation.rendered",
            json!({ "surface_id": "s", "kind": "surface", "reason": "loop" }),
        ),
        (
            "presentation.fallback",
            json!({ "kind": "surface", "reason": "bad" }),
        ),
        (
            "ui.action.recorded",
            json!({ "surface_id": "s", "action_id": "a", "client_action_id": "c",
                "kind": "persist_state", "revision": 1, "payload": { "value": "A" } }),
        ),
        ("ui.surface.removed", json!({ "surface_id": "s" })),
        (
            "import.done",
            json!({ "batch": 1, "state": "done", "report": { "bots": 1 } }),
        ),
        ("import.undone", json!({ "batch": 1 })),
    ]
}

fn event(kind: &str, (bot, thread, turn): (i64, i64, Option<i64>), body: &Value) -> NewEvent {
    let mut e = NewEvent::new(kind, "bot", body.to_string());
    (e.bot_id, e.thread_id, e.turn_id) = (Some(bot), Some(thread), turn);
    e
}

#[tokio::test]
async fn an_old_conversation_with_events_of_removed_kinds_still_opens() {
    let mut c = Client::fresh("old-events");
    c.post("/api/auth/setup", json!({ "password": "longenough" }))
        .await;
    let bot = c.post("/api/bots", json!({ "name": "old" })).await.json["id"]
        .as_i64()
        .unwrap();
    let thread = c.get(&format!("/api/bots/{bot}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    let at = |turn| (bot, thread, turn);
    for (kind, turn, body) in [
        ("chat.user", None, json!({ "text": "compare the plans" })),
        ("turn.started", Some(1), json!({})),
        ("text.done", Some(1), json!({ "text": "A costs less" })),
    ] {
        c.db.append(event(kind, at(turn), &body)).await.unwrap();
    }
    for (kind, body) in removed_kinds() {
        assert!(
            anybot_core::event_def(kind).is_none(),
            "{kind} is written again"
        );
        // inside the turn, as the Bot wrote them, and outside it, as the page did
        for turn in [Some(1), None] {
            c.db.append_retired(event(kind, at(turn), &body))
                .await
                .unwrap();
        }
    }
    let ended = json!({ "reason": "done", "usage": {} });
    c.db.append(event("turn.ended", at(Some(1)), &ended))
        .await
        .unwrap();

    let mut c = c.restarted();
    let r = c.get(&format!("/api/threads/{thread}/messages")).await;
    assert_eq!(r.status, StatusCode::OK);
    let items = r.json["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{items:?}");
    assert_eq!(items[0]["text"], "compare the plans");
    assert_eq!(
        (&items[1]["text"], &items[1]["status"]),
        (&json!("A costs less"), &json!("done"))
    );
    let tasks = c.get("/api/tasks").await;
    assert_eq!(tasks.json["tasks"].as_array().unwrap().len(), 1);
    let id = tasks.json["tasks"][0]["id"].as_i64().unwrap();
    assert_eq!(
        c.get(&format!("/api/tasks/{id}")).await.status,
        StatusCode::OK
    );
}

// A conversation an earlier version brought from the old one keeps showing, and is still found.
#[tokio::test]
async fn an_imported_conversation_still_shows_and_is_found() {
    let mut c = Client::fresh("old-imported");
    c.post("/api/auth/setup", json!({ "password": "longenough" }))
        .await;
    let bot = c.post("/api/bots", json!({ "name": "old" })).await.json["id"]
        .as_i64()
        .unwrap();
    let thread = c.get(&format!("/api/bots/{bot}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    for body in [
        json!({ "role": "user", "text": "pack for Hokkaido", "at": 1_700_000_000_000_i64 }),
        json!({ "role": "bot", "text": "take a coat", "at": 1_700_000_001_000_i64,
            "tools": ["browser: open weather"] }),
    ] {
        let mut e = event("chat.imported", (bot, thread, None), &body);
        e.actor = "import".into();
        c.db.append(e).await.unwrap();
    }

    let mut c = c.restarted();
    let r = c.get(&format!("/api/threads/{thread}/messages")).await;
    let items = r.json["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{items:?}");
    assert_eq!(items[0]["text"], "pack for Hokkaido");
    assert_eq!(items[1]["text"], "take a coat");
    assert!(items[1].to_string().contains("browser: open weather"));
    let last = c.db.bot_activity().await.unwrap();
    assert_eq!(last[0].line, "take a coat");
    let hits = c.db.search_messages("Hokkaido", None, 10).await.unwrap();
    assert_eq!(hits.len(), 1);
}
