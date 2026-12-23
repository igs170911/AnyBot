//! Tests of the 「現在」 page's data.

use anybot_store::NewEvent;
use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::api::flow_runs::tests::{bot, flow, settled};
use crate::api::flows::tests::login;
use crate::test_support::Client;

async fn ev(c: &Client, at: (i64, i64), kind: &str, body: Value) {
    let mut e = NewEvent::new(kind, "bot", body.to_string());
    e.bot_id = Some(at.0);
    e.thread_id = Some(at.1);
    e.turn_id = Some(1);
    c.db.append(e).await.unwrap();
}

async fn ask(c: &Client, bot: i64, text: &str) -> (i64, i64) {
    let at = (bot, c.db.create_thread(bot).await.unwrap().unwrap().id);
    ev(c, at, "chat.user", json!({ "text": text })).await;
    ev(c, at, "turn.started", json!({})).await;
    at
}

#[tokio::test]
async fn it_hands_out_the_card_to_answer_and_how_the_rest_stands() {
    let mut c = login("now-api").await;
    let b = bot(&mut c, "小幫手").await;
    let waits = ask(&c, b, "寄報價單").await;
    let card = json!({ "id": "q", "kind": "ask", "question": "要寄給誰？",
                       "choices": ["王先生", "李小姐"], "deadline_ms": 0 });
    ev(&c, waits, "loop.paused", card).await;
    let works = ask(&c, b, "整理名單").await;
    let failed = ask(&c, b, "重新發文").await;
    let end = json!({ "reason": "failed", "error_kind": "auth_invalid", "message": "bad key" });
    ev(&c, failed, "turn.ended", end).await;

    let r = c.get("/api/now").await;
    assert_eq!(r.status, StatusCode::OK);
    let one = &r.json["waiting"][0];
    assert_eq!(one["thread_id"], waits.1);
    assert_eq!(one["ask"]["turn_id"], 1);
    assert_eq!(one["ask"]["card"]["kind"], "ask", "{one}");
    assert_eq!(one["ask"]["card"]["question"], "要寄給誰？");
    assert_eq!(r.json["running"][0]["thread_id"], works.1);
    let over = &r.json["recent"][0];
    assert_eq!(over["error"]["kind"], "auth_invalid");
    assert_eq!(over["unseen"], true);
}

// FR-wf-8
#[tokio::test]
async fn a_workflow_waiting_for_the_person_is_on_it_with_its_question() {
    let mut c = login("now-api-flow").await;
    let g = json!({ "nodes": [{ "id": 1, "type": "trigger" },
                              { "id": 2, "type": "prompt", "text": "三則新聞" },
                              { "id": 3, "type": "approve", "prompt": "可以發出去嗎？" },
                              { "id": 4, "type": "output", "notify": true, "text": "{結果}" }],
                    "edges": [{ "from": 1, "to": 2 }, { "from": 2, "to": 3 }, { "from": 3, "to": 4 }] });
    let id = flow(&mut c, g).await;
    c.post(&format!("/api/flows/{id}/run"), json!({})).await;
    let run = settled(&mut c, id, 10).await["id"].clone();
    let r = c.get("/api/now").await;
    let one = &r.json["flows"][0];
    assert_eq!((&one["run_id"], &one["flow_id"]), (&run, &json!(id)));
    assert_eq!(
        (&one["name"], &one["prompt"]),
        (&json!("晨報"), &json!("可以發出去嗎？"))
    );
    let run = run.as_i64().unwrap();
    c.post(&format!("/api/flow-runs/{run}/continue"), json!({}))
        .await;
    settled(&mut c, id, 10).await;
    assert_eq!(c.get("/api/now").await.json["flows"], json!([]));
}
