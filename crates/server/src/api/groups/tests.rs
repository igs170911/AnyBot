//! Tests of the section API.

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

async fn put(c: &mut Client, url: &str, body: serde_json::Value) -> crate::test_support::Reply {
    c.send(axum::http::Method::PUT, url, Some(body), &[]).await
}

#[tokio::test]
async fn groups_need_login() {
    let mut c = Client::fresh("groups_login");
    assert_eq!(c.get("/api/groups").await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn group_crud_and_name_rules() {
    let mut c = login("group_crud").await;
    let r = c.post("/api/groups", json!({"name": " 工作 "})).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["name"], "工作");
    let a = r.json["id"].as_i64().unwrap();
    let r = c.post("/api/groups", json!({"name": "工作"})).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.json["error"], "已經有叫這個名字的分區");
    let r = c.post("/api/groups", json!({"name": "  "})).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let b = c.post("/api/groups", json!({"name": "家"})).await.json["id"]
        .as_i64()
        .unwrap();
    let r = c
        .send(
            axum::http::Method::PUT,
            &format!("/api/groups/{b}"),
            Some(json!({"move": "up"})),
            &[],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let names: Vec<_> = r.json["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(names, ["家", "工作"]);
    assert_eq!(
        put(&mut c, "/api/groups/999", json!({"name": "x"}))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        put(&mut c, "/api/groups/999", json!({})).await.status,
        StatusCode::BAD_REQUEST
    );
    let r = c
        .send(
            axum::http::Method::DELETE,
            &format!("/api/groups/{a}"),
            None,
            &[],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        c.get("/api/groups").await.json["groups"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );
}

#[tokio::test]
async fn bot_group_via_put_and_delete() {
    let mut c = login("bot_group").await;
    let g = c.post("/api/groups", json!({"name": "工作"})).await.json["id"]
        .as_i64()
        .unwrap();
    let bot = c.post("/api/bots", json!({"name": "Ann"})).await.json["id"]
        .as_i64()
        .unwrap();
    let url = format!("/api/bots/{bot}");
    let r = put(&mut c, &url, json!({"group_id": 12345})).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = put(&mut c, &url, json!({"group_id": g})).await;
    assert_eq!(r.json["group_id"], g);
    // other edits keep the section
    let r = put(&mut c, &url, json!({"description": "x"})).await;
    assert_eq!(r.json["group_id"], g);
    // deleting the section frees the Bot
    c.send(
        axum::http::Method::DELETE,
        &format!("/api/groups/{g}"),
        None,
        &[],
    )
    .await;
    assert!(c.get(&url).await.json["group_id"].is_null());
    let r = c
        .send(
            axum::http::Method::PUT,
            &url,
            Some(json!({"group_id": g})),
            &[],
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}
