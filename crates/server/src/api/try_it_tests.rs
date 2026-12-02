//! Tests of the try-it call: input checks, the tally of one call and the log line it leaves.

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::http::{StatusCode, header};
use axum::routing::post;
use serde_json::{Value, json};

use super::*;
use crate::test_support::Client;

const ANSWER: &str = concat!(
    "data: {\"choices\":[{\"delta\":{\"content\":\"ok\"},\"finish_reason\":\"stop\"}]}\n\n",
    "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":11,\"completion_tokens\":4}}\n\n",
    "data: [DONE]\n\n",
);

/// A service that records the JSON body of each chat request it gets.
async fn recording_service() -> (String, Arc<Mutex<Vec<Value>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    let app = Router::new().route(
        "/v1/chat/completions",
        post(move |axum::Json(b): axum::Json<Value>| {
            let log = log.clone();
            async move {
                log.lock().unwrap().push(b);
                ([(header::CONTENT_TYPE, "text/event-stream")], ANSWER)
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (base, seen)
}

async fn login(name: &str) -> Client {
    let mut c = Client::fresh(name);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

async fn add(c: &mut Client, base: &str) -> i64 {
    let body = json!({"name": "s", "protocol": "openai", "base_url": base});
    c.post("/api/providers", body).await.json["id"]
        .as_i64()
        .unwrap()
}

async fn try_with(c: &mut Client, id: i64, body: Value) -> crate::test_support::Reply {
    c.post(&format!("/api/providers/{id}/try"), body).await
}

fn logged_calls(events: Vec<anybot_store::Event>) -> Vec<Value> {
    events
        .into_iter()
        .filter(|e| e.data.kind == "model.call")
        .map(|e| serde_json::from_str(&e.data.body).unwrap())
        .collect()
}

#[test]
fn the_tally_keeps_the_last_usage_and_the_error_with_keys_hidden() {
    let mut t = Tally::default();
    t.see(&Event::Usage {
        input: 1,
        output: 2,
        cache_read: 3,
        cache_write: 4,
    });
    t.see(&Event::Usage {
        input: 10,
        output: 20,
        cache_read: 30,
        cache_write: 40,
    });
    assert_eq!(
        (t.input, t.output, t.cache_read, t.cache_write),
        (10, 20, 30, 40)
    );
    assert!(t.error_kind.is_none());
    t.see(&Event::Done {
        reason: anybot_provider::DoneReason::Stop,
    });
    assert!(t.error_kind.is_none());
    let err = Event::error(anybot_provider::ProviderError {
        kind: anybot_provider::ErrorKind::AuthInvalid,
        message: "bad key sk-abcdefghijklmnopqrstuvwxyz0123456789".to_owned(),
    });
    t.see(&err);
    assert!(t.error_kind.is_some());
    assert!(
        !t.error_message
            .as_deref()
            .unwrap()
            .contains("abcdefghijklmnop")
    );
}

#[test]
fn a_frame_is_one_data_line_of_the_events_json() {
    let f = frame(&Event::Done {
        reason: anybot_provider::DoneReason::Stop,
    })
    .unwrap();
    let text = format!("{f:?}");
    assert!(text.contains("done"), "{text}");
}

#[tokio::test]
async fn an_empty_model_a_blank_question_or_one_over_the_limit_is_refused() {
    let mut c = login("try-input").await;
    let (base, seen) = recording_service().await;
    let id = add(&mut c, &base).await;
    let too_long = "字".repeat(MAX_TEXT + 1);
    for body in [
        json!({"model": "", "text": "hi"}),
        json!({"model": "   ", "text": "hi"}),
        json!({"model": "m", "text": "  \n "}),
        json!({"model": "m", "text": too_long}),
    ] {
        let r = try_with(&mut c, id, body).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST);
        assert_eq!(r.json["code"], "try_need");
    }
    assert!(
        seen.lock().unwrap().is_empty(),
        "nothing reached the service"
    );
    assert!(logged_calls(c.db.read_since(0, 100).await.unwrap()).is_empty());
}

#[tokio::test]
async fn a_question_of_exactly_the_limit_is_accepted() {
    let mut c = login("try-limit").await;
    let (base, seen) = recording_service().await;
    let id = add(&mut c, &base).await;
    let r = try_with(
        &mut c,
        id,
        json!({"model": "m", "text": "字".repeat(MAX_TEXT)}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn an_unknown_service_is_a_404_and_needs_a_login() {
    let mut c = login("try-unknown").await;
    let r = try_with(&mut c, 999, json!({"model": "m", "text": "hi"})).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let mut stranger = Client::fresh("try-nologin");
    let r = try_with(&mut stranger, 1, json!({"model": "m", "text": "hi"})).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn the_model_name_is_trimmed_and_the_question_is_sent_as_the_user_turn() {
    let mut c = login("try-trim").await;
    let (base, seen) = recording_service().await;
    let id = add(&mut c, &base).await;
    let r = try_with(&mut c, id, json!({"model": "  gpt-x  ", "text": "你好嗎"})).await;
    assert_eq!(r.status, StatusCode::OK);
    let got = seen.lock().unwrap()[0].clone();
    assert_eq!(got["model"], "gpt-x");
    assert!(got["messages"].to_string().contains("你好嗎"), "{got}");
    let call = &logged_calls(c.db.read_since(0, 100).await.unwrap())[0];
    assert_eq!(call["model"], "gpt-x");
    assert_eq!(
        (call["input"].as_u64(), call["output"].as_u64()),
        (Some(11), Some(4))
    );
}

#[tokio::test]
async fn each_try_leaves_one_log_line_without_the_question_or_the_answer() {
    let mut c = login("try-log").await;
    let (base, _seen) = recording_service().await;
    let id = add(&mut c, &base).await;
    for _ in 0..2 {
        try_with(&mut c, id, json!({"model": "m", "text": "機密問題"})).await;
    }
    let events = c.db.read_since(0, 100).await.unwrap();
    let raw: Vec<&str> = events
        .iter()
        .filter(|e| e.data.kind == "model.call")
        .map(|e| e.data.body.as_str())
        .collect();
    assert_eq!(raw.len(), 2);
    assert!(
        raw.iter()
            .all(|b| !b.contains("機密") && !b.contains("\"ok\""))
    );
    let calls = logged_calls(events);
    assert!(
        calls
            .iter()
            .all(|b| b["provider_id"] == id && b["error_kind"].is_null())
    );
}
