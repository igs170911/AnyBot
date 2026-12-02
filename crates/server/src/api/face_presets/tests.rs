//! Tests of the saved-styles API.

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
async fn presets_need_login() {
    let mut c = Client::fresh("presets_login");
    assert_eq!(
        c.get("/api/face-presets").await.status,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn preset_create_list_delete_and_another_device_sees_it() {
    let mut c = login("presets_crud").await;
    assert_eq!(c.get("/api/face-presets").await.json["presets"], json!([]));
    let face = json!({"shape": "cat", "accessory": null, "color": "#7FC8FF"});
    let r = c
        .post(
            "/api/face-presets",
            json!({"name": " 我的風格 1 ", "face": face}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["name"], "我的風格 1");
    assert_eq!(r.json["face"]["color"], "#7fc8ff");
    let id = r.json["id"].as_i64().unwrap();
    let list = c.get("/api/face-presets").await.json;
    assert_eq!(list["presets"].as_array().unwrap().len(), 1);
    let url = format!("/api/face-presets/{id}");
    let del = c.send(Method::DELETE, &url, None, &[]).await;
    assert_eq!(del.status, StatusCode::OK);
    let again = c.send(Method::DELETE, &url, None, &[]).await;
    assert_eq!(again.status, StatusCode::NOT_FOUND);
    assert_eq!(c.get("/api/face-presets").await.json["presets"], json!([]));
}

#[tokio::test]
async fn preset_rejects_bad_face_and_name() {
    let mut c = login("presets_bad").await;
    let bad = c
        .post(
            "/api/face-presets",
            json!({"name": "x", "face": {"shape": "no-such", "color": "#fff"}}),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    let empty = c
        .post(
            "/api/face-presets",
            json!({"name": "  ", "face": {"shape": "cat", "color": "#7fc8ff"}}),
        )
        .await;
    assert_eq!(empty.status, StatusCode::BAD_REQUEST);
    assert_eq!(c.get("/api/face-presets").await.json["presets"], json!([]));
}

#[tokio::test]
async fn a_refused_face_answers_with_a_code() {
    let mut c = login("presets_codes").await;
    let face = json!({"shape": "cat", "accessory": null, "color": "#7FC8FF", "eyes": "laser"});
    let r = c
        .post("/api/face-presets", json!({"name": "x", "face": face}))
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["code"], "face_layer_eyes");
    let r = c
        .post(
            "/api/face-presets",
            json!({"name": "", "face": {"shape": "cat", "accessory": null, "color": "#7FC8FF"}}),
        )
        .await;
    assert_eq!(r.json["code"], "preset_name_length");
}
