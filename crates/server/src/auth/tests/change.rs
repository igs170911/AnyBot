//! Tests of changing the password from a device (FR-set-17).

use axum::http::StatusCode;
use serde_json::json;

use crate::test_support::Client;

async fn owner(name: &str) -> Client {
    let mut c = Client::fresh(name);
    let r = c
        .post(
            "/api/auth/setup",
            json!({"password": "longenough", "device_name": "laptop"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

// FR-set-17
#[tokio::test]
async fn changing_the_password_keeps_this_device_and_signs_the_others_out() {
    let mut a = owner("change-ok").await;
    let mut phone = a.another();
    let login = json!({"password": "longenough", "device_name": "phone"});
    assert_eq!(
        phone.post("/api/auth/login", login.clone()).await.status,
        StatusCode::OK
    );

    let r = a
        .post(
            "/api/auth/password",
            json!({"old": "longenough", "new": "brand-new-pass"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    assert_eq!(r.json["devices_logged_out"], 1);
    assert_eq!(a.get("/api/devices").await.status, StatusCode::OK);
    assert_eq!(
        phone.get("/api/devices").await.status,
        StatusCode::UNAUTHORIZED
    );

    // the old password no longer opens it, the new one does
    let mut later = a.another();
    let r = later.post("/api/auth/login", login).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = later
        .post(
            "/api/auth/login",
            json!({"password": "brand-new-pass", "device_name": "phone"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
}

// FR-set-17
#[tokio::test]
async fn a_wrong_old_password_changes_nothing() {
    let mut a = owner("change-wrong").await;
    let r = a
        .post(
            "/api/auth/password",
            json!({"old": "not-the-one", "new": "brand-new-pass"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.json["code"], "wrong_password");
    let mut later = a.another();
    let r = later
        .post(
            "/api/auth/login",
            json!({"password": "longenough", "device_name": "x"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
}

// NFR-set-6
#[tokio::test]
async fn guessing_the_old_password_locks_like_a_login() {
    let mut a = owner("change-lock").await;
    let bad = json!({"old": "not-the-one", "new": "brand-new-pass"});
    for _ in 0..4 {
        assert_eq!(
            a.post("/api/auth/password", bad.clone()).await.status,
            StatusCode::UNAUTHORIZED
        );
    }
    let r = a.post("/api/auth/password", bad).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn a_short_new_password_or_no_login_is_refused() {
    let mut a = owner("change-short").await;
    let r = a
        .post(
            "/api/auth/password",
            json!({"old": "longenough", "new": "short"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["code"], "password_short");
    let mut stranger = a.another();
    let r = stranger
        .post(
            "/api/auth/password",
            json!({"old": "longenough", "new": "brand-new-pass"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}
