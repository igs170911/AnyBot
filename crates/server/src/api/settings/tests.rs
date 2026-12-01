//! Tests of the settings API.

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

async fn put(c: &mut Client, key: &str, value: serde_json::Value) -> crate::test_support::Reply {
    c.send(
        Method::PUT,
        &format!("/api/settings/{key}"),
        Some(json!({ "value": value })),
        &[],
    )
    .await
}

#[tokio::test]
async fn settings_need_login() {
    let mut c = Client::fresh("settings_login");
    assert_eq!(
        c.get("/api/settings/appearance.theme").await.status,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn setting_default_then_device_value() {
    let mut a = login("settings_device").await;
    let r = a.get("/api/settings/appearance.theme").await;
    assert_eq!(r.json, json!({"value": "system", "source": "builtin"}));
    let r = put(&mut a, "appearance.theme", json!("dark")).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json, json!({"value": "dark", "source": "device"}));
    // another device still sees the default
    let mut b = a.another();
    let r = b
        .post("/api/auth/login", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let r = b.get("/api/settings/appearance.theme").await;
    assert_eq!(r.json, json!({"value": "system", "source": "builtin"}));
}

#[tokio::test]
async fn setting_rejects_bad_value_and_key() {
    let mut a = login("settings_bad").await;
    let r = put(&mut a, "appearance.theme", json!("purple")).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["error"], "只能選：light、dark、system");
    assert_eq!(
        put(&mut a, "nope", json!(1)).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        put(&mut a, "bot.max_steps", json!(5)).await.status,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn system_setting_is_shared() {
    let mut a = login("settings_system").await;
    let r = put(&mut a, "system.timezone", json!("Asia/Taipei")).await;
    assert_eq!(r.json, json!({"value": "Asia/Taipei", "source": "system"}));
    let r = put(&mut a, "system.timezone", json!("Mars/Base")).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}
