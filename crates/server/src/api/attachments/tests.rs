//! Tests of uploading and downloading attachments.

use axum::http::{Method, StatusCode, header};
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

async fn raw(c: &mut Client, path: &str, body: Vec<u8>) -> crate::test_support::Reply {
    c.send_bytes(Method::POST, path, body).await
}

#[tokio::test]
async fn upload_needs_login() {
    let mut c = Client::fresh("attach_login");
    let r = raw(&mut c, "/api/attachments?name=a.txt", b"x".to_vec()).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        c.get("/api/attachments/ab12").await.status,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn upload_gets_random_id_and_download_is_safe() {
    let mut c = login("attach_roundtrip").await;
    let r = raw(
        &mut c,
        "/api/attachments?name=%E5%A0%B1%E5%91%8A.html",
        b"<script>1</script>".to_vec(),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let id = r.json["id"].as_str().unwrap().to_owned();
    assert_eq!(id.len(), 32);
    assert!(!id.contains("報告"));
    assert_eq!(r.json["name"], "報告.html");
    assert_eq!(r.json["image"], false);
    let d = c.get(&format!("/api/attachments/{id}")).await;
    assert_eq!(d.status, StatusCode::OK);
    assert_eq!(d.text, "<script>1</script>");
    // a page is never served as a page
    assert_eq!(d.headers[header::CONTENT_TYPE], "application/octet-stream");
    assert_eq!(d.headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert!(
        d.headers[header::CONTENT_DISPOSITION]
            .to_str()
            .unwrap()
            .starts_with("attachment;")
    );
    assert_eq!(
        c.get("/api/attachments/zz").await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn picture_is_known_by_content_not_name() {
    let mut c = login("attach_image").await;
    let png = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3];
    let r = raw(&mut c, "/api/attachments?name=x.txt", png.to_vec()).await;
    assert_eq!(r.json["image"], true);
    assert_eq!(r.json["mime"], "image/png");
    let fake = raw(
        &mut c,
        "/api/attachments?name=x.png",
        b"not a picture".to_vec(),
    )
    .await;
    assert_eq!(fake.json["image"], false);
}

#[tokio::test]
async fn upload_over_50mb_rejected() {
    let mut c = login("attach_big").await;
    let big = vec![0u8; super::MAX_FILE_BYTES + 1];
    let r = raw(&mut c, "/api/attachments?name=big.bin", big).await;
    assert_eq!(r.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert!(r.text.contains("「big.bin」超過 50 MB"));
}

#[tokio::test]
async fn send_with_attachment_stores_event() {
    let mut c = login("attach_send").await;
    let bot = c.post("/api/bots", json!({"name": "小附"})).await.json["id"]
        .as_i64()
        .unwrap();
    let t = c.get(&format!("/api/bots/{bot}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    let up = raw(&mut c, "/api/attachments?name=a.txt", b"hello".to_vec()).await;
    let id = up.json["id"].as_str().unwrap().to_owned();
    let url = format!("/api/threads/{t}/messages");
    let bad = c
        .post(
            &url,
            json!({"client_id": "x", "text": "", "attachments": ["nope"]}),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    let empty = c.post(&url, json!({"client_id": "y", "text": ""})).await;
    assert_eq!(empty.status, StatusCode::BAD_REQUEST);
    let ok = c
        .post(
            &url,
            json!({"client_id": "z", "text": "", "attachments": [id]}),
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK);
    let page = c.get(&url).await.json;
    assert_eq!(page["items"][0]["attachments"][0]["name"], "a.txt");
    assert_eq!(page["items"][0]["attachments"][0]["bytes"], 5);
}
