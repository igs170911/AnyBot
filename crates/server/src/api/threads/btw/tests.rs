//! Tests of `/btw`: the stream it answers with, what it refuses, and that the thread stays as it was.

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::http::{StatusCode, header};
use axum::routing::post;
use serde_json::{Value, json};

use super::{MAX_EARLIER, MAX_TEXT};
use crate::test_support::Client;

const ANSWER: &str = concat!(
    "data: {\"choices\":[{\"delta\":{\"content\":\"blue\"},\"finish_reason\":\"stop\"}]}\n\n",
    "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":11,\"completion_tokens\":4}}\n\n",
    "data: [DONE]\n\n",
);

type Seen = Arc<Mutex<Vec<Value>>>;

/// A logged-in client, a Bot whose model answers [`ANSWER`], and its thread.
async fn rig(name: &str) -> (Client, i64, Seen) {
    let seen = Seen::default();
    let log = seen.clone();
    let app = Router::new().route(
        "/v1/chat/completions",
        post(move |axum::Json(b): axum::Json<Value>| {
            log.lock().unwrap().push(b);
            std::future::ready(([(header::CONTENT_TYPE, "text/event-stream")], ANSWER))
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await });

    let mut c = Client::fresh(name);
    c.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    let service = json!({"name": "s", "protocol": "openai", "base_url": base});
    let provider = c.post("/api/providers", service).await.json["id"]
        .as_i64()
        .unwrap();
    let bot = c.post("/api/bots", json!({"name": "小聊"})).await.json["id"]
        .as_i64()
        .unwrap();
    let main = anybot_store::BotModel {
        rank: 0,
        provider_id: provider,
        model: "m".into(),
        thinking: "auto".into(),
    };
    c.db.set_bot_models(bot, vec![main]).await.unwrap();
    let thread = thread_of(&mut c, bot).await;
    (c, thread, seen)
}

async fn thread_of(c: &mut Client, bot: i64) -> i64 {
    c.get(&format!("/api/bots/{bot}/thread")).await.json["id"]
        .as_i64()
        .unwrap()
}

#[tokio::test]
async fn the_answer_streams_and_the_thread_stays_as_it_was() {
    let (mut c, t, seen) = rig("btw-ok").await;
    let earlier: Vec<Value> = (0..MAX_EARLIER + 2)
        .map(|n| json!({"question": format!("q{n}."), "answer": format!("a{n}.")}))
        .collect();
    let body = json!({"question": "  what colour?  ", "earlier": earlier});
    let r = c.post(&format!("/api/threads/{t}/btw"), body).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.headers[header::CONTENT_TYPE], "text/event-stream");
    let types: Vec<Value> = r
        .text
        .lines()
        .filter_map(|l| l.strip_prefix("data: "))
        .map(|l| serde_json::from_str::<Value>(l).unwrap()["type"].clone())
        .collect();
    assert_eq!(types, ["text_delta", "done"]);
    assert!(r.text.contains("blue"));
    let sent = seen.lock().unwrap()[0]["messages"].to_string();
    assert!(sent.contains("what colour?"), "{sent}");
    assert!(
        !sent.contains("q1.") && sent.contains("q2.") && sent.contains("a9."),
        "the newest ones go along: {sent}"
    );
    assert!(c.db.thread_history(t).await.unwrap().is_empty());
}

#[tokio::test]
async fn it_refuses_blank_and_overlong_questions_groups_and_strangers() {
    let (mut c, t, seen) = rig("btw-refuse").await;
    let url = format!("/api/threads/{t}/btw");
    for body in [
        json!({"question": " \n "}),
        json!({"question": "字".repeat(MAX_TEXT + 1)}),
        json!({"question": "x", "earlier": [{"question": "", "answer": "a"}]}),
    ] {
        let r = c.post(&url, body).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST);
        assert_eq!(r.json["code"], "message_bad");
    }
    let r = c
        .post("/api/threads/999/btw", json!({"question": "x"}))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    c.post("/api/bots", json!({"name": "second"})).await;
    let group = c.post("/api/bots", json!({"kind": "group"})).await.json["id"]
        .as_i64()
        .unwrap();
    let g = thread_of(&mut c, group).await;
    let r = c
        .post(&format!("/api/threads/{g}/btw"), json!({"question": "x"}))
        .await;
    assert_eq!(r.json["code"], "btw_group", "{}", r.text);
    assert!(seen.lock().unwrap().is_empty(), "no model was asked");
    let mut stranger = Client::fresh("btw-stranger");
    let r = stranger.post(&url, json!({"question": "x"})).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}
