//! The service API against the real model husky (run by `make check-all`).

use anybot_provider::husky::{Husky, Xai};
use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::test_support::Client;

async fn saved(name: &str) -> (Client, i64) {
    let mut c = Client::fresh(name);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let h = match Husky::load() {
        Ok(h) => h,
        Err(e) => unreachable!("{e}"),
    };
    let body = json!({"name": "husky", "protocol": "openai", "base_url": h.url, "key": h.key});
    let r = c.post("/api/providers", body).await;
    assert_eq!(r.status, StatusCode::OK);
    let id = r.json["id"].as_i64().unwrap();
    (c, id)
}

// FR-prov-4
#[tokio::test]
#[ignore = "real husky; run by make check-all"]
async fn real_husky_test_button_lists_and_stores_the_models() {
    let (mut c, id) = saved("real_provider_test").await;
    let r = c
        .post(&format!("/api/providers/{id}/test"), json!({}))
        .await;
    assert_eq!(r.json["ok"], true, "{}", r.json);
    let models: Vec<&str> = r.json["models"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    for m in ["husky", "kleekai", "malamute"] {
        assert!(models.contains(&m), "{m} missing from {models:?}");
    }
    let list = c.get("/api/providers").await.json;
    assert_eq!(list["providers"][0]["last_test_ok"], true);
    assert!(list["providers"][0]["model_count"].as_i64().unwrap() >= 3);
}

// FR-prov-4
#[tokio::test]
#[ignore = "real husky; run by make check-all"]
async fn real_husky_try_streams_an_answer_and_logs_the_call() {
    let (mut c, id) = saved("real_provider_try").await;
    let r = c
        .post(
            &format!("/api/providers/{id}/try"),
            json!({"model": Husky::MODEL, "text": "Reply with one word: pong"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let events: Vec<Value> = r
        .text
        .lines()
        .filter_map(|l| l.strip_prefix("data:"))
        .map(|d| serde_json::from_str(d.trim()).unwrap())
        .collect();
    let kinds: Vec<&str> = events.iter().map(|e| e["type"].as_str().unwrap()).collect();
    assert!(
        kinds.contains(&"text_delta") && kinds.contains(&"usage"),
        "{kinds:?}"
    );
    assert_eq!(kinds.last(), Some(&"done"));
    let logged = c.db.read_since(0, 100).await.unwrap();
    let call = logged.iter().find(|e| e.data.kind == "model.call").unwrap();
    let b: Value = serde_json::from_str(&call.data.body).unwrap();
    assert!(b["input"].as_u64().unwrap() > 0 && b["output"].as_u64().unwrap() > 0);
    assert_eq!(b["error_kind"], Value::Null);
    // the key is stored sealed and never logged
    let key = Husky::load().map(|h| h.key).unwrap_or_default();
    assert!(!call.data.body.contains(&key));
}

// FR-prov-4
#[tokio::test]
#[ignore = "real xAI (models list only, free); run by make check-all"]
async fn paid_xai_test_button_lists_grok() {
    let mut c = Client::fresh("paid_xai_test");
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let x = match Xai::load() {
        Ok(x) => x,
        Err(e) => unreachable!("{e}"),
    };
    let body = json!({"name": "xAI", "protocol": "openai", "base_url": x.url, "key": x.key});
    let id = c.post("/api/providers", body).await.json["id"]
        .as_i64()
        .unwrap();
    let r = c
        .post(&format!("/api/providers/{id}/test"), json!({}))
        .await;
    assert_eq!(r.json["ok"], true, "{}", r.json);
    assert!(
        r.json["models"].to_string().contains(Xai::MODEL),
        "{}",
        r.json
    );
}
