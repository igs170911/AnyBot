//! The tasks and usage API.

use anybot_store::NewEvent;
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::test_support::Client;

async fn login(name: &str) -> Client {
    let mut c = Client::fresh(name);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

async fn ev(c: &Client, bot: i64, thread: i64, kind: &str, body: Value) {
    let mut e = NewEvent::new(kind, "bot", body.to_string());
    e.bot_id = Some(bot);
    e.thread_id = Some(thread);
    e.turn_id = Some(1);
    c.db.append(e).await.unwrap();
}

#[tokio::test]
async fn tasks_list_in_order_and_show_what_they_did() {
    let mut c = login("tasks-api").await;
    ev(&c, 1, 10, "chat.user", json!({ "text": "old one" })).await;
    ev(&c, 1, 10, "turn.started", json!({})).await;
    ev(
        &c,
        1,
        10,
        "turn.ended",
        json!({ "reason": "done", "provider_id": 1 }),
    )
    .await;
    ev(&c, 2, 11, "chat.user", json!({ "text": "now waiting" })).await;
    ev(&c, 2, 11, "turn.started", json!({})).await;
    let call =
        json!({ "id": "a", "name": "read_file", "kind": "read", "args": { "path": "x.txt" } });
    ev(&c, 2, 11, "tool.call", call).await;
    ev(
        &c,
        2,
        11,
        "tool.finished",
        json!({ "id": "a", "outcome": "done", "text": "ok" }),
    )
    .await;
    ev(&c, 2, 11, "gate.asked", json!({ "id": "b" })).await;
    let r = c.get("/api/tasks").await;
    let tasks = r.json["tasks"].as_array().unwrap();
    assert_eq!(tasks[0]["text"], "now waiting");
    assert_eq!(tasks[0]["status"], "waiting");
    assert_eq!(tasks[1]["status"], "done");
    let counts = c.get("/api/tasks/counts").await;
    assert_eq!(
        (
            counts.json["waiting"].as_i64(),
            counts.json["running"].as_i64()
        ),
        (Some(1), Some(0))
    );
    let id = tasks[0]["id"].as_i64().unwrap();
    let d = c.get(&format!("/api/tasks/{id}")).await;
    assert_eq!(d.json["steps"][0]["target"], "x.txt");
    assert_eq!(d.json["task"]["reads"], 1);
    assert_eq!(
        c.get("/api/tasks/999999").await.status,
        StatusCode::NOT_FOUND
    );
    let by_bot = c.get("/api/tasks?bot=1").await;
    assert_eq!(by_bot.json["tasks"].as_array().unwrap().len(), 1);
}

// FR-act-16
#[tokio::test]
async fn usage_by_day_with_prices_set_in_manage() {
    let mut c = login("usage-api").await;
    let p = c
        .post(
            "/api/providers",
            json!({"name": "svc", "protocol": "openai", "base_url": "http://127.0.0.1:1/v1"}),
        )
        .await;
    let pid = p.json["id"].as_i64().unwrap();
    ev(&c, 1, 10, "chat.user", json!({ "text": "x" })).await;
    let call = json!({
        "provider_id": pid, "model": "m",
        "input": 2000, "output": 1000, "cache_read": 6000, "cache_write": 500
    });
    ev(&c, 1, 10, "model.call", call).await;
    let r = c.get("/api/usage").await;
    assert_eq!(r.json["days"][0]["input"], 2000);
    assert_eq!(r.json["days"][0]["cache_read"], 6000);
    assert_eq!(r.json["days"][0]["cache_write"], 500);
    assert_eq!(r.json["days"][0]["unpriced"], true);
    let bad = c
        .send(
            Method::PUT,
            &format!("/api/usage/prices/{pid}"),
            Some(json!({"price_in": -1, "price_out": 1})),
            &[],
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    let ok = c
        .send(
            Method::PUT,
            &format!("/api/usage/prices/{pid}"),
            Some(json!({"price_in": 1.0, "price_out": 2.0})),
            &[],
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK);
    let r = c.get("/api/usage").await;
    // $1 in, $2 out: 2000 fresh, 6000 read at half, 500 written at 1.25, 1000 out
    assert!((r.json["days"][0]["cost"].as_f64().unwrap() - 0.007_625).abs() < 1e-9);
    let list = c.get("/api/usage/prices").await;
    assert_eq!(list.json["prices"][0]["price_out"], 2.0);
}

#[tokio::test]
async fn search_reaches_every_event_and_export_follows_the_filters() {
    let mut c = login("tasks-export").await;
    ev(&c, 1, 10, "chat.user", json!({ "text": "first" })).await;
    let call =
        json!({ "id": "a", "name": "shell", "kind": "run", "args": { "command": "ls zebra" } });
    ev(&c, 1, 10, "tool.call", call).await;
    ev(&c, 2, 11, "chat.user", json!({ "text": "other" })).await;
    let hit = c.get("/api/tasks?q=zebra").await;
    assert_eq!(hit.json["tasks"].as_array().unwrap().len(), 1);
    let r = c.get("/api/tasks/export?q=zebra").await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(
        r.headers["content-disposition"]
            .to_str()
            .unwrap()
            .starts_with("attachment")
    );
    let tasks = r.json["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0]["step_list"][0]["target"], "ls zebra");
    let all = c.get("/api/tasks/export").await;
    assert_eq!(all.json["tasks"].as_array().unwrap().len(), 2);
}
