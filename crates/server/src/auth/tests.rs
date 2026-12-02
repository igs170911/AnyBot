//! Tests of setup, login, lockout and sessions.

mod devices;
mod guard;

use axum::http::{StatusCode, header};
use serde_json::json;

use crate::test_support::Client;

#[tokio::test]
async fn first_visit_requires_set_password() {
    let mut c = Client::fresh("setup");
    let r = c.get("/api/auth/state").await;
    assert_eq!(r.json, json!({"password_set": false, "logged_in": false}));

    // login before any password exists is refused
    let r = c
        .post(
            "/api/auth/login",
            json!({"password": "whatever1", "device_name": "x"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);

    // too short
    let r = c
        .post("/api/auth/setup", json!({"password": "short"}))
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert!(r.json["error"].as_str().unwrap().contains("密碼"));
    // the web translates the code, so it comes with its parameters
    assert_eq!(r.json["code"], "password_short");
    assert!(r.json["params"]["n"].as_str().is_some());

    let r = c
        .post(
            "/api/auth/setup",
            json!({"password": "longenough", "device_name": "laptop"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let cookie = r.headers.get(header::SET_COOKIE).unwrap().to_str().unwrap();
    assert!(cookie.starts_with("anybot_session="));
    assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"));
    assert!(cookie.contains("Path=/"));

    let r = c.get("/api/auth/state").await;
    assert_eq!(r.json, json!({"password_set": true, "logged_in": true}));

    // a second setup is refused, and a stranger is not logged in
    let r = c
        .post("/api/auth/setup", json!({"password": "another-one"}))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let mut other = c.another();
    let r = other.get("/api/auth/state").await;
    assert_eq!(r.json, json!({"password_set": true, "logged_in": false}));

    // normal login works and sets a cookie
    let r = other
        .post(
            "/api/auth/login",
            json!({"password": "longenough", "device_name": "phone"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(other.cookie.is_some());
}

#[tokio::test]
async fn wrong_password_locks_after_5() {
    let mut c = Client::fresh("lockout");
    c.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    let mut other = c.another();
    let bad = json!({"password": "nope-nope", "device_name": "x"});
    for _ in 0..4 {
        let r = other.post("/api/auth/login", bad.clone()).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    }
    let r = other.post("/api/auth/login", bad.clone()).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    let secs = r.json["retry_after_secs"].as_u64().unwrap();
    assert!((1..=60).contains(&secs));

    // even the right password is refused while locked
    let good = json!({"password": "longenough", "device_name": "x"});
    let r = other.post("/api/auth/login", good).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(other.cookie.is_none());
}

#[tokio::test]
async fn lockout_is_per_ip() {
    let mut owner = Client::fresh("lockout-ip");
    owner
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    let mut attacker = owner.another().at_ip([10, 0, 0, 99]);
    let bad = json!({"password": "nope-nope", "device_name": "x"});
    for _ in 0..5 {
        attacker.post("/api/auth/login", bad.clone()).await;
    }
    let r = attacker.post("/api/auth/login", bad).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);

    let mut other = owner.another();
    let good = json!({"password": "longenough", "device_name": "phone"});
    let r = other.post("/api/auth/login", good).await;
    assert_eq!(r.status, StatusCode::OK);
}
