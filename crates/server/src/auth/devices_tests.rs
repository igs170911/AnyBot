//! Tests of logout and the device list: answers, cookies and the events they leave.

use axum::http::{Method, StatusCode, header};
use serde_json::json;

use crate::test_support::Client;

async fn signed_in(name: &str) -> Client {
    let mut c = Client::fresh(name);
    let r = c
        .post(
            "/api/auth/setup",
            json!({"password": "longenough", "device_name": "桌機"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    c
}

async fn second_device(c: &Client) -> Client {
    let mut other = c.another();
    let r = other
        .post(
            "/api/auth/login",
            json!({"password": "longenough", "device_name": "手機"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    other
}

#[tokio::test]
async fn the_list_marks_only_the_asking_device_as_current() {
    let mut a = signed_in("devices-current").await;
    let mut b = second_device(&a).await;
    for (who, current) in [(&mut a, "桌機"), (&mut b, "手機")] {
        let list = who.get("/api/devices").await.json;
        let rows = list["devices"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        for row in rows {
            assert_eq!(row["current"] == true, row["name"] == current, "{row}");
            for field in ["id", "user_agent", "created_ms", "last_seen_ms"] {
                assert!(row.get(field).is_some(), "{field}");
            }
        }
    }
}

#[tokio::test]
async fn logout_answers_ok_clears_the_cookie_and_records_which_device() {
    let mut a = signed_in("devices-logout").await;
    let id = a.db.list_devices().await.unwrap()[0].id.clone();
    let r = a.post("/api/auth/logout", json!({})).await;
    assert_eq!((r.status, &r.json), (StatusCode::OK, &json!({"ok": true})));
    let cookie = r.headers[header::SET_COOKIE].to_str().unwrap();
    assert!(cookie.contains("Max-Age=0"), "{cookie}");
    assert_eq!(a.get("/api/devices").await.status, StatusCode::UNAUTHORIZED);
    let events = a.db.read_since(0, 50).await.unwrap();
    let e = events
        .iter()
        .find(|e| e.data.kind == "auth.logout")
        .unwrap();
    assert_eq!(e.data.body, json!({"device_id": id}).to_string());
}

#[tokio::test]
async fn revoking_another_device_keeps_this_one_signed_in_and_sends_no_cookie() {
    let mut a = signed_in("devices-revoke-other").await;
    let mut b = second_device(&a).await;
    let other =
        b.db.list_devices()
            .await
            .unwrap()
            .into_iter()
            .find(|d| d.name == "手機")
            .unwrap()
            .id;
    let r = a
        .send(Method::DELETE, &format!("/api/devices/{other}"), None, &[])
        .await;
    assert_eq!((r.status, &r.json), (StatusCode::OK, &json!({"ok": true})));
    assert!(r.headers.get(header::SET_COOKIE).is_none());
    assert_eq!(b.get("/api/devices").await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(a.get("/api/devices").await.status, StatusCode::OK);
    let events = a.db.read_since(0, 50).await.unwrap();
    let e = events
        .iter()
        .find(|e| e.data.kind == "device.revoked")
        .unwrap();
    let body: serde_json::Value = serde_json::from_str(&e.data.body).unwrap();
    assert_eq!(body["device_id"], other.as_str());
    assert_ne!(body["by"], other.as_str());
}

#[tokio::test]
async fn revoking_this_very_device_also_clears_its_cookie() {
    let mut a = signed_in("devices-revoke-self").await;
    let me = a.db.list_devices().await.unwrap()[0].id.clone();
    let r = a
        .send(Method::DELETE, &format!("/api/devices/{me}"), None, &[])
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(
        r.headers[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .contains("Max-Age=0")
    );
}

#[tokio::test]
async fn revoking_an_unknown_device_is_a_404_with_its_code_and_logs_nothing() {
    let mut a = signed_in("devices-revoke-unknown").await;
    let r = a
        .send(Method::DELETE, "/api/devices/nosuchid", None, &[])
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(r.json["code"], "not_found_device");
    let events = a.db.read_since(0, 50).await.unwrap();
    assert!(events.iter().all(|e| e.data.kind != "device.revoked"));
}

#[tokio::test]
async fn a_device_without_a_name_says_so_and_shows_the_address_it_uses_now() {
    let mut a = Client::fresh("devices-unnamed");
    a.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    // it goes on from another network than it signed in on
    a.peer = ([10, 189, 19, 204], 5000).into();
    let row = a.get("/api/devices").await.json["devices"][0].clone();
    assert_eq!(
        (&row["name"], &row["ip"]),
        (&json!(""), &json!("10.189.19.204"))
    );
}
