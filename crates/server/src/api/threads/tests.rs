//! Tests of the chat API.

use std::time::Duration;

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

async fn bot(c: &mut Client) -> i64 {
    let r = c.post("/api/bots", json!({"name": "小聊"})).await;
    assert_eq!(r.status, StatusCode::OK);
    r.json["id"].as_i64().unwrap()
}

// NFR-chat-7
#[tokio::test]
async fn chat_needs_login() {
    let mut c = Client::fresh("chat_login");
    assert_eq!(
        c.get("/api/bots/1/thread").await.status,
        StatusCode::UNAUTHORIZED
    );
    let r = c
        .post(
            "/api/threads/1/messages",
            json!({"client_id": "a", "text": "x"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn thread_is_made_once_per_bot() {
    let mut c = login("chat_thread").await;
    let b = bot(&mut c).await;
    let t1 = c.get(&format!("/api/bots/{b}/thread")).await;
    let t2 = c.get(&format!("/api/bots/{b}/thread")).await;
    assert_eq!(t1.status, StatusCode::OK);
    assert_eq!(t1.json["id"], t2.json["id"]);
    assert_eq!(t1.json["running"], false);
    assert_eq!(
        c.get("/api/bots/999/thread").await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn send_checks_input_and_a_bot_without_models_fails_the_turn() {
    let mut c = login("chat_send").await;
    let b = bot(&mut c).await;
    let t = c.get(&format!("/api/bots/{b}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    let url = format!("/api/threads/{t}/messages");
    let r = c.post(&url, json!({"client_id": "", "text": "x"})).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = c.post(&url, json!({"client_id": "a", "text": "  "})).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = c
        .post(&url, json!({"client_id": "a", "text": "你好"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let again = c
        .post(&url, json!({"client_id": "a", "text": "你好"}))
        .await;
    assert_eq!(again.json["duplicate"], true);
    assert_eq!(again.json["seq"], r.json["seq"]);
    let mut page = Value::Null;
    for _ in 0..1000 {
        page = c.get(&url).await.json;
        let items = page["items"].as_array().map_or(0, Vec::len);
        if page["running"] == false && items == 2 && page["items"][1]["status"] != "running" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(page["items"][0]["kind"], "user");
    assert_eq!(page["items"][1]["status"], "failed");
    assert_eq!(page["items"][1]["error"]["kind"], "no_model");
    assert_eq!(page["has_more"], false);
}

#[tokio::test]
async fn unknown_thread_and_queue_item_are_not_found() {
    let mut c = login("chat_404").await;
    assert_eq!(
        c.get("/api/threads/99/messages").await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        c.post("/api/threads/99/stop", json!({})).await.status,
        StatusCode::NOT_FOUND
    );
    let b = bot(&mut c).await;
    let t = c.get(&format!("/api/bots/{b}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    let stop = c.post(&format!("/api/threads/{t}/stop"), json!({})).await;
    assert_eq!(stop.json["stopped"], false);
    let r = c
        .post(&format!("/api/threads/{t}/queue/5/cancel"), json!({}))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = c
        .post(&format!("/api/threads/{t}/queue/5/now"), json!({}))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

async fn settled(c: &mut Client, url: &str, items: usize) -> Value {
    let mut page = Value::Null;
    for _ in 0..1000 {
        page = c.get(url).await.json;
        let n = page["items"].as_array().map_or(0, Vec::len);
        let last = &page["items"][n.saturating_sub(1)];
        if page["running"] == false && n == items && last["status"] != "running" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    page
}

#[tokio::test]
async fn regenerate_and_resend_api() {
    let mut c = login("chat_regen").await;
    let b = bot(&mut c).await;
    let t = c.get(&format!("/api/bots/{b}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    let regen = format!("/api/threads/{t}/regenerate");
    let resend = format!("/api/threads/{t}/resend");
    let url = format!("/api/threads/{t}/messages");
    // nothing to regenerate or resend yet
    assert_eq!(
        c.post(&regen, json!({})).await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        c.post(&resend, json!({})).await.status,
        StatusCode::BAD_REQUEST
    );
    // a Bot without models fails the turn; retrying it makes a new failed turn
    let r = c.post(&url, json!({"client_id": "a", "text": "嗨"})).await;
    assert_eq!(r.status, StatusCode::OK);
    settled(&mut c, &url, 2).await;
    // the answer exists, so the message is not "without reply"
    assert_eq!(
        c.post(&resend, json!({})).await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(c.post(&regen, json!({})).await.status, StatusCode::OK);
    let page = settled(&mut c, &url, 2).await;
    assert_eq!(page["items"][1]["turn_id"], 2);
    assert_eq!(page["items"][1]["status"], "failed");
    // `?fallback=true` lets the main model rest first, then runs the same way
    let with_fallback = format!("{regen}?fallback=true");
    assert_eq!(
        c.post(&with_fallback, json!({})).await.status,
        StatusCode::OK
    );
    settled(&mut c, &url, 2).await;
    assert_eq!(
        c.post("/api/threads/99/regenerate", json!({})).await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn draft_roundtrip_and_clear() {
    let mut c = login("chat_draft").await;
    let b = bot(&mut c).await;
    let t = c.get(&format!("/api/bots/{b}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    let url = format!("/api/threads/{t}/draft");
    assert_eq!(c.get(&url).await.json["text"], "");
    let put = |text: &str| Some(json!({ "text": text }));
    let r = c.send(Method::PUT, &url, put("寫一半"), &[]).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(c.get(&url).await.json["text"], "寫一半");
    c.send(Method::PUT, &url, put(""), &[]).await;
    assert_eq!(c.get(&url).await.json["text"], "");
    let gone = c.get("/api/threads/99/draft").await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
}

// FR-thr-2
#[tokio::test]
async fn last_thread_falls_back_when_deleted() {
    let mut c = login("chat_last").await;
    let b = bot(&mut c).await;
    let first = c.get(&format!("/api/bots/{b}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    let second = c
        .post(&format!("/api/bots/{b}/threads"), json!({}))
        .await
        .json["id"]
        .as_i64()
        .unwrap();
    // the newest one is opened until this device looks at another
    assert_eq!(opened(&mut c, b).await, second);
    let v = c
        .post(&format!("/api/threads/{first}/viewed"), json!({}))
        .await;
    assert_eq!(v.status, StatusCode::OK);
    assert_eq!(opened(&mut c, b).await, first);
    let del = c
        .send(Method::DELETE, &format!("/api/threads/{first}"), None, &[])
        .await;
    assert_eq!(del.status, StatusCode::OK);
    assert_eq!(opened(&mut c, b).await, second);
}

async fn opened(c: &mut Client, bot: i64) -> i64 {
    c.get(&format!("/api/bots/{bot}/thread")).await.json["id"]
        .as_i64()
        .unwrap()
}

#[tokio::test]
async fn stop_answers_with_returned_list() {
    let mut c = login("chat_stop_returned").await;
    let b = bot(&mut c).await;
    let t = opened(&mut c, b).await;
    let r = c.post(&format!("/api/threads/{t}/stop"), json!({})).await;
    assert_eq!(r.json["stopped"], false);
    assert_eq!(r.json["returned"], json!([]));
}

// FR-wf-22: a message typed beside the canvas carries which workflow is open
#[tokio::test]
async fn a_message_beside_the_canvas_carries_the_workflow() {
    let mut c = login("chat_canvas").await;
    let b = bot(&mut c).await;
    let t = c.get(&format!("/api/bots/{b}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    let f = c.post("/api/flows", json!({"name": "晨報"})).await.json["id"]
        .as_i64()
        .unwrap();
    let url = format!("/api/threads/{t}/messages");
    for (id, canvas) in [("a", f), ("b", 999)] {
        let body = json!({"client_id": id, "text": "這個", "canvas": canvas});
        assert_eq!(c.post(&url, body).await.status, StatusCode::OK);
    }
    let users =
        c.db.thread_events_of_kind(t, "chat.user", 0, u64::MAX)
            .await
            .unwrap();
    let canvas: Vec<Value> = users
        .iter()
        .map(|u| serde_json::from_str::<Value>(&u.data.body).unwrap()["canvas"].clone())
        .collect();
    assert_eq!(canvas[0], json!({"id": f, "name": "晨報"}));
    // a workflow that is gone is left out
    assert!(canvas.iter().skip(1).all(Value::is_null), "{canvas:?}");
}

#[tokio::test]
async fn a_voice_message_stores_the_voice_flag_on_the_user_event() {
    let mut c = login("chat_voice").await;
    let b = bot(&mut c).await;
    let t = opened(&mut c, b).await;
    let url = format!("/api/threads/{t}/messages");
    let body = json!({"client_id": "v1", "text": "哈囉", "voice": true});
    assert_eq!(c.post(&url, body).await.status, StatusCode::OK);
    let users =
        c.db.thread_events_of_kind(t, "chat.user", 0, u64::MAX)
            .await
            .unwrap();
    let v: Value = serde_json::from_str(&users[0].data.body).unwrap();
    assert_eq!(v["voice"], json!(true));
}
