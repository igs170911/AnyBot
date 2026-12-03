//! Tests of the skill API.

use anybot_skills::pack::{Incoming, pack};
use anybot_store::NewSkill;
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

pub(super) async fn add(c: &Client, name: &str, extra: &str) -> i64 {
    let md = format!("---\nname: {name}\ndescription: {name} 說明\n{extra}---\n內容");
    let p = pack(vec![Incoming::new("SKILL.md", md)]).unwrap();
    let s = NewSkill {
        id: None,
        name: p.meta.name,
        description: p.meta.description,
        source: "manual".into(),
        builtin_key: None,
        note: String::new(),
        files: p.files,
    };
    c.db.skill_save(s).await.unwrap().0
}

#[tokio::test]
async fn skills_need_login() {
    let mut c = Client::fresh("skills_login");
    assert_eq!(
        c.get("/api/bots/1/skills").await.status,
        StatusCode::UNAUTHORIZED
    );
}

// FR-chat-6
#[tokio::test]
async fn the_slash_menu_lists_what_the_bot_is_offered() {
    let mut c = login("skills_slash").await;
    let bot = c.post("/api/bots", json!({"name": "甲"})).await.json["id"]
        .as_i64()
        .unwrap();
    add(&c, "xlsx", "argument-hint: \"[file]\"\n").await;
    let off = add(&c, "pdf", "").await;
    c.db.skill_set_enabled(off, false).await.unwrap();
    let r = c.get(&format!("/api/bots/{bot}/skills")).await;
    assert_eq!(r.status, StatusCode::OK);
    let list = r.json["skills"].as_array().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["name"], "xlsx");
    assert_eq!(list[0]["hint"], "[file]");
    assert_eq!(
        c.get("/api/bots/9999/skills").await.status,
        StatusCode::NOT_FOUND
    );
}
