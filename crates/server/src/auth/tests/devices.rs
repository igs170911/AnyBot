//! Tests of logout, the device list and revoking.

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::test_support::Client;

async fn logged_in(first: &Client, name: &str) -> Client {
    let mut c = first.another();
    let r = c
        .post(
            "/api/auth/login",
            json!({"password": "longenough", "device_name": name}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

async fn first_device(name: &str) -> Client {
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

#[tokio::test]
async fn device_stays_logged_in() {
    let mut a = first_device("stay").await;
    for _ in 0..3 {
        assert_eq!(a.get("/api/devices").await.status, StatusCode::OK);
    }
    // a server restart (same database, new process state) keeps the cookie valid
    let mut again = a.restarted();
    let r = again.get("/api/auth/state").await;
    assert_eq!(r.json, json!({"password_set": true, "logged_in": true}));

    let mut b = logged_in(&a, "phone").await;
    let r = b.get("/api/devices").await;
    let list = r.json["devices"].as_array().unwrap();
    assert_eq!(list.len(), 2);
    let me: Vec<_> = list.iter().filter(|d| d["current"] == true).collect();
    assert_eq!(me.len(), 1);
    assert_eq!(me[0]["name"], "phone");
}

#[tokio::test]
async fn logged_out_device_gets_401() {
    let mut a = first_device("out").await;
    let mut b = logged_in(&a, "phone").await;
    let mut c = logged_in(&a, "tablet").await;

    // logout revokes this device only
    let old = b.cookie.clone();
    assert_eq!(
        b.post("/api/auth/logout", json!({})).await.status,
        StatusCode::OK
    );
    assert!(b.cookie.is_none());
    b.cookie = old;
    assert_eq!(b.get("/api/devices").await.status, StatusCode::UNAUTHORIZED);

    // another device revokes the tablet
    let list = a.get("/api/devices").await.json;
    let tablet = list["devices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["name"] == "tablet")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = a
        .send(Method::DELETE, &format!("/api/devices/{tablet}"), None, &[])
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(c.get("/api/devices").await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(a.get("/api/devices").await.status, StatusCode::OK);
    let r = a
        .send(Method::DELETE, &format!("/api/devices/{tablet}"), None, &[])
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // login, logout and revoke were logged as events
    let kinds: Vec<String> =
        a.db.read_since(0, 100)
            .await
            .unwrap()
            .into_iter()
            .map(|e| e.data.kind)
            .collect();
    for k in ["auth.setup", "auth.login", "auth.logout", "device.revoked"] {
        assert!(kinds.iter().any(|x| x == k), "missing {k}");
    }
}
