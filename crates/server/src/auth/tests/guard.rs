//! Tests of the login check and same-origin rule.

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::test_support::Client;

// NFR-sys-13
#[tokio::test]
async fn api_requires_login() {
    let mut c = Client::fresh("guard-login");
    for path in ["/api/devices"] {
        assert_eq!(c.get(path).await.status, StatusCode::UNAUTHORIZED, "{path}");
    }
    let r = c.post("/api/auth/logout", json!({})).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    // the public ones answer without a login
    assert_eq!(c.get("/api/auth/state").await.status, StatusCode::OK);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(c.get("/api/devices").await.status, StatusCode::OK);
    // a made-up cookie is not a login
    let mut fake = c.another();
    fake.cookie = Some("0".repeat(64));
    assert_eq!(
        fake.get("/api/devices").await.status,
        StatusCode::UNAUTHORIZED
    );
}

// NFR-sys-13
#[tokio::test]
async fn foreign_origin_is_refused() {
    let mut c = Client::fresh("guard-origin");
    let host = ("host", "anybot.local:7700");
    let body = || Some(json!({"password": "longenough"}));
    let r = c
        .send(
            Method::POST,
            "/api/auth/setup",
            body(),
            &[host, ("origin", "http://evil.example")],
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = c
        .send(
            Method::POST,
            "/api/auth/setup",
            body(),
            &[host, ("origin", "null")],
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    // same origin and no origin are fine
    let r = c
        .send(
            Method::POST,
            "/api/auth/setup",
            body(),
            &[host, ("origin", "http://anybot.local:7700")],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let r = c
        .send(
            Method::POST,
            "/api/auth/logout",
            Some(json!({})),
            &[host, ("origin", "https://elsewhere")],
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    // reads are not restricted by Origin
    let r = c
        .send(
            Method::GET,
            "/api/devices",
            None,
            &[host, ("origin", "http://evil.example")],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let r = c
        .send(Method::POST, "/api/auth/logout", Some(json!({})), &[host])
        .await;
    assert_eq!(r.status, StatusCode::OK);
}
