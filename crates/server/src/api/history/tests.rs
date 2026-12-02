//! Tests of the history API.

use axum::http::StatusCode;
use serde_json::json;

use crate::test_support::Client;

async fn login(name: &str) -> Client {
    let mut c = Client::fresh(name);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

#[tokio::test]
async fn history_needs_login() {
    let mut c = Client::fresh("history_login");
    assert_eq!(
        c.get("/api/history/system").await.status,
        StatusCode::UNAUTHORIZED
    );
}

// FR-set-5
#[tokio::test]
async fn a_system_setting_change_is_listed_and_can_be_put_back() {
    let mut c = login("history_system").await;
    let r = c
        .send(
            axum::http::Method::PUT,
            "/api/settings/provider.idle_timeout_s",
            Some(json!({"value": 90})),
            &[],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let h = c.get("/api/history/system").await;
    let first = &h.json["changes"][0];
    assert_eq!(first["key"], "provider.idle_timeout_s");
    assert_eq!(first["before"], json!(null));
    assert_eq!(first["after"], 90);
    let seq = first["seq"].as_u64().unwrap();
    let back = c
        .post(&format!("/api/history/{seq}/revert"), json!({}))
        .await;
    assert_eq!(back.status, StatusCode::OK);
    let now = c.get("/api/settings/provider.idle_timeout_s").await;
    assert_eq!(now.json["source"], "builtin");
    let gone = c.post("/api/history/99999/revert", json!({})).await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_bot_change_shows_what_it_was() {
    let mut c = login("history_bot").await;
    let made = c.post("/api/bots", json!({"name": "小研"})).await;
    let id = made.json["id"].as_i64().unwrap();
    let r = c
        .send(
            axum::http::Method::PUT,
            &format!("/api/bots/{id}"),
            Some(json!({"instructions": "新的指示"})),
            &[],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let h = c.get(&format!("/api/history/bot/{id}")).await;
    let ch = &h.json["changes"][0];
    assert_eq!(ch["key"], "instructions");
    assert_eq!(ch["after"], "新的指示");
    assert_eq!(ch["restorable"], true);
    let seq = ch["seq"].as_u64().unwrap();
    let back = c
        .post(
            &format!("/api/history/{seq}/revert?key=instructions"),
            json!({}),
        )
        .await;
    assert_eq!(back.status, StatusCode::OK);
    let bot = c.get(&format!("/api/bots/{id}")).await;
    assert_ne!(bot.json["instructions"], "新的指示");
    assert_eq!(
        c.get("/api/history/bot/999").await.status,
        StatusCode::NOT_FOUND
    );
}
