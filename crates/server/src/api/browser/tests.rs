//! Tests of the browser profiles API.

use axum::http::{Method, StatusCode};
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
async fn the_browser_page_needs_login() {
    let mut c = Client::fresh("browser_login");
    assert_eq!(c.get("/api/browser").await.status, StatusCode::UNAUTHORIZED);
}

// FR-br-2
#[tokio::test]
async fn a_profile_is_added_and_given_to_bots_and_the_list_says_so() {
    let mut c = login("browser_profiles").await;
    let first = c.get("/api/browser").await;
    assert_eq!(first.status, StatusCode::OK);
    assert!(first.json["available"].is_boolean());
    assert_eq!(first.json["profiles"], json!([]));
    let bad = c.post("/api/browser/profiles", json!({"name": "  "})).await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    let made = c
        .post("/api/browser/profiles", json!({"name": " Work "}))
        .await;
    assert_eq!(made.status, StatusCode::OK);
    assert_eq!(made.json["name"], "Work");
    let id = made.json["id"].as_i64().unwrap_or(0);
    let bot = c.post("/api/bots", json!({"name": "Helper"})).await.json["id"]
        .as_i64()
        .unwrap_or(0);
    let url = format!("/api/browser/profiles/{id}/bots");
    let put = c
        .send(Method::PUT, &url, Some(json!({"bots": [bot]})), &[])
        .await;
    assert_eq!(put.status, StatusCode::OK);
    let list = c.get("/api/browser").await.json;
    assert_eq!(list["profiles"][0]["bots"], json!([bot]));
    let nobody = c
        .send(Method::PUT, &url, Some(json!({"bots": [9999]})), &[])
        .await;
    assert_eq!(nobody.status, StatusCode::NOT_FOUND);
    let missing = c
        .send(
            Method::PUT,
            "/api/browser/profiles/9999/bots",
            Some(json!({"bots": []})),
            &[],
        )
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_live_view_needs_login() {
    let mut c = Client::fresh("browser_live_login");
    assert_eq!(
        c.get("/api/threads/1/browser/live").await.status,
        StatusCode::UNAUTHORIZED
    );
}

// FR-br-14
#[tokio::test]
async fn taking_over_needs_an_open_tab_and_input_needs_taking_over() {
    let mut c = login("browser_take").await;
    let off = c.get("/api/threads/1/browser").await;
    assert_eq!(off.json, json!({"live": false, "taken": false}));
    let none = c
        .send(
            Method::PUT,
            "/api/threads/1/browser/taken",
            Some(json!({"taken": true})),
            &[],
        )
        .await;
    assert_eq!(none.status, StatusCode::NOT_FOUND);
    let back = c
        .send(
            Method::PUT,
            "/api/threads/1/browser/taken",
            Some(json!({"taken": false})),
            &[],
        )
        .await;
    assert_eq!(back.status, StatusCode::OK);
    let typed = c
        .post(
            "/api/threads/1/browser/input",
            json!({"type": "text", "text": "x"}),
        )
        .await;
    assert_eq!(typed.status, StatusCode::CONFLICT);
}
