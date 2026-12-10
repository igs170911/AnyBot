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

async fn bot(c: &mut Client) -> i64 {
    c.post("/api/bots", json!({"name": "甲"})).await.json["id"]
        .as_i64()
        .unwrap()
}

// FR-skill-9, FR-skill-10, FR-skill-22
#[tokio::test]
async fn ticks_and_the_switch_are_kept_apart() {
    let mut c = login("skills_ticks").await;
    let b = bot(&mut c).await;
    let a = add(&c, "alpha", "").await;
    let z = add(&c, "zeta", "").await;
    let r = c
        .send(
            axum::http::Method::PUT,
            &format!("/api/bots/{b}/skill-ticks"),
            Some(json!({"ids": [z]})),
            &[],
        )
        .await;
    assert_eq!(r.json["ids"], json!([z]));
    c.db.set_setting(
        "bot.skills.mode",
        anybot_store::Target::Bot(b),
        json!("selected"),
        "t",
    )
    .await
    .unwrap();
    let names = |r: &crate::test_support::Reply| -> Vec<String> {
        r.json["skills"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["name"].as_str().unwrap().to_owned())
            .collect()
    };
    let r = c.get(&format!("/api/bots/{b}/skills")).await;
    assert_eq!(names(&r), ["zeta"]);
    // switching the skill off hides it; switching on again keeps the tick
    let off = c
        .send(
            axum::http::Method::PUT,
            &format!("/api/skills/{z}/enabled"),
            Some(json!({"enabled": false})),
            &[],
        )
        .await;
    assert_eq!(off.status, StatusCode::OK);
    assert!(names(&c.get(&format!("/api/bots/{b}/skills")).await).is_empty());
    let _ = c
        .send(
            axum::http::Method::PUT,
            &format!("/api/skills/{z}/enabled"),
            Some(json!({"enabled": true})),
            &[],
        )
        .await;
    assert_eq!(
        names(&c.get(&format!("/api/bots/{b}/skills")).await),
        ["zeta"]
    );
    let all = c.get("/api/skills").await;
    assert_eq!(all.json["skills"].as_array().unwrap().len(), 2);
    let _ = a;
}

// FR-skill-16, FR-skill-17
#[tokio::test]
async fn trusting_makes_rules_for_that_bot_only() {
    let mut c = login("skills_trust").await;
    let b = bot(&mut c).await;
    let id = add(&c, "tool", "allowed-tools: \"Bash(frobnicate:*)\"\n").await;
    let t = c.get(&format!("/api/skills/{id}/allowed-tools")).await;
    assert_eq!(t.json["tools"], json!(["Bash(frobnicate:*)"]));
    let r = c
        .post(
            &format!("/api/skills/{id}/allowed-tools/rules"),
            json!({"bot": b}),
        )
        .await;
    assert_eq!(r.json["rules"][0]["target"], "frobnicate");
    let s = c
        .post(&format!("/api/skills/{id}/trust"), json!({"bot": b}))
        .await;
    let first = s.json["rules"][0]["target"].as_str().unwrap().to_owned();
    assert!(first.contains(&format!("skills-cache/{id}/")), "{first}");
    let bad = c
        .post(&format!("/api/skills/{id}/trust"), json!({"bot": 9999}))
        .await;
    assert_eq!(bad.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_ticks_of_a_bot_read_back_and_an_unknown_bot_is_not_found() {
    let mut c = login("skills_ticks_read").await;
    let b = bot(&mut c).await;
    let none = c.get(&format!("/api/bots/{b}/skill-ticks")).await;
    assert_eq!(none.status, StatusCode::OK, "{}", none.text);
    assert_eq!(none.json["ids"], json!([]));
    let lost = c.get("/api/bots/9999/skill-ticks").await;
    assert_eq!(lost.status, StatusCode::NOT_FOUND);
}
