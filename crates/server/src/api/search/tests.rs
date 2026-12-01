//! Tests of the search API.

use anybot_store::NewEvent;
use axum::http::StatusCode;
use serde_json::json;

use crate::test_support::Client;

fn enc(s: &str) -> String {
    s.bytes().map(|b| format!("%{b:02X}")).collect()
}

async fn login(name: &str) -> Client {
    let mut c = Client::fresh(name);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

async fn thread_of(c: &mut Client, name: &str) -> (i64, i64) {
    let bot = c.post("/api/bots", json!({"name": name})).await.json["id"]
        .as_i64()
        .unwrap();
    let t = c.get(&format!("/api/bots/{bot}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    (bot, t)
}

async fn said(c: &Client, thread: i64, text: &str) -> u64 {
    let mut e = NewEvent::new("chat.user", "user", json!({ "text": text }).to_string());
    e.thread_id = Some(thread);
    c.db.append(e).await.unwrap()
}

#[tokio::test]
async fn search_api() {
    let mut c = Client::fresh("search_login");
    assert_eq!(
        c.get("/api/search?q=abc").await.status,
        StatusCode::UNAUTHORIZED
    );
    let mut c = login("search_api").await;
    let (b1, t1) = thread_of(&mut c, "甲").await;
    let (b2, t2) = thread_of(&mut c, "乙").await;
    let seq = said(&c, t1, "今天吃拉麵好不好").await;
    said(&c, t2, "拉麵湯頭怎麼熬").await;
    let all = c.get(&format!("/api/search?q={}", enc("拉麵"))).await;
    assert_eq!(all.status, StatusCode::OK);
    assert_eq!(all.json["results"].as_array().unwrap().len(), 2);
    let one = c
        .get(&format!("/api/search?q={}&bot={b1}", enc("拉麵")))
        .await
        .json;
    let hit = &one["results"][0];
    assert_eq!(one["results"].as_array().unwrap().len(), 1);
    assert_eq!(
        (hit["bot_id"].as_i64(), hit["thread_id"].as_i64()),
        (Some(b1), Some(t1))
    );
    assert_eq!(hit["seq"], seq);
    assert!(hit["snippet"].as_str().unwrap().contains("拉麵"));
    let none = c
        .get(&format!("/api/search?q={}&bot={b2}", enc("好不好")))
        .await
        .json;
    assert!(none["results"].as_array().unwrap().is_empty());
    assert!(
        c.get("/api/search").await.json["results"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let long = "字".repeat(101);
    assert_eq!(
        c.get(&format!("/api/search?q={}", enc(&long))).await.status,
        StatusCode::BAD_REQUEST
    );
}
