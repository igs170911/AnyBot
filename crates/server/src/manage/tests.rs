//! The `anybot` tool changes AnyBot through the same API as the pages, as the Bot.

use anybot_tools::{Permit, ToolContext};
use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::state::AppState;
use crate::test_support::{Client, temp_db, vault_of};

async fn with_state(name: &str) -> (Client, AppState) {
    let db = temp_db(name);
    let state = AppState::new(db.clone(), vault_of(&db));
    let mut c = Client::with_state(db, state.clone());
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    (c, state)
}

fn ctx(state: &AppState, bot: i64) -> ToolContext {
    ToolContext {
        db: state.db().clone(),
        bot_id: bot,
        thread_id: 1,
        turn_id: 1,
        step: 1,
        call_id: "m1".into(),
        stop: tokio::sync::watch::channel(false).1,
        permit: Permit::unchecked(),
        sees: false,
        more: None,
    }
}

async fn call(state: &AppState, bot: i64, args: Value) -> anybot_tools::ToolOutput {
    let tool = state
        .agent()
        .toolbox()
        .find("anybot")
        .expect("the tool is there");
    tool.run(args, ctx(state, bot)).await
}

#[tokio::test]
async fn a_bot_changes_its_own_persona_and_the_change_is_logged() {
    let (mut c, state) = with_state("manage_persona").await;
    let b = c.post("/api/bots", json!({"name": "小幫手"})).await.json["id"]
        .as_i64()
        .unwrap();
    let before = c.db.read_since(0, 5000).await.unwrap().len();
    let args = json!({"method": "PUT", "path": format!("/api/bots/{b}"),
        "body": {"instructions": "只用台語回答"}});
    let out = call(&state, b, args).await;
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.starts_with("200"), "{}", out.text);
    let got = c.get(&format!("/api/bots/{b}")).await.json;
    assert_eq!(got["instructions"], "只用台語回答", "{got}");
    let events = c.db.read_since(0, 5000).await.unwrap();
    assert!(events.len() > before, "the change wrote events");
    let read = call(&state, b, json!({"method": "GET", "path": "/bots"})).await;
    assert!(
        !read.is_error && read.text.contains("小幫手"),
        "{}",
        read.text
    );
}

#[tokio::test]
async fn paths_for_people_only_are_refused_and_errors_come_back() {
    let (_c, state) = with_state("manage_blocked").await;
    let out = call(&state, 1, json!({"method": "GET", "path": "/devices"})).await;
    assert!(
        out.is_error && out.text.contains("only for people"),
        "{}",
        out.text
    );
    let out = call(&state, 1, json!({"method": "GET", "path": "/bots/99999"})).await;
    assert!(out.is_error && out.text.starts_with("404"), "{}", out.text);
    let out = call(&state, 1, json!({"method": "TRACE", "path": "/bots"})).await;
    assert!(out.is_error);
}

#[tokio::test]
async fn a_request_from_outside_cannot_pretend_to_be_a_bot() {
    let (mut c, _state) = with_state("manage_forged").await;
    c.cookie = None;
    assert_eq!(c.get("/api/bots").await.status, StatusCode::UNAUTHORIZED);
    let r = c
        .send(
            axum::http::Method::PUT,
            "/api/bots/1",
            Some(json!({"instructions": "x"})),
            &[("x-bot-caller", "1")],
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

#[test]
fn the_switch_is_off_until_turned_on() {
    let def = anybot_core::find("bot.tools.manage").expect("the setting exists");
    assert_eq!(def.default_value(), json!(false));
    assert_eq!(
        anybot_tools::Tool::category(&super::ManageTool::default()),
        Some("manage")
    );
}

#[tokio::test]
async fn the_tool_is_hidden_from_a_bot_until_its_switch_is_on() {
    let (mut c, state) = with_state("manage_offered").await;
    let b = c.post("/api/bots", json!({"name": "A"})).await.json["id"]
        .as_i64()
        .unwrap();
    let names = |state: &AppState| {
        let (state, db) = (state.clone(), state.db().clone());
        async move {
            let tools = state.agent().toolbox().offered(&db, b).await;
            tools
                .iter()
                .map(|t| t.name().to_owned())
                .collect::<Vec<_>>()
        }
    };
    assert!(!names(&state).await.contains(&"anybot".to_owned()));
    let r = c
        .send(
            axum::http::Method::PUT,
            &format!("/api/settings/bot.tools.manage?bot={b}"),
            Some(json!({"value": true})),
            &[],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    assert!(names(&state).await.contains(&"anybot".to_owned()));
}

// What is written after `?` goes to the page asked, and the path is cleaned the same way with or without it
#[tokio::test]
async fn a_question_in_the_address_is_kept() {
    let (mut c, state) = with_state("manage_query").await;
    let made = c.post("/api/bots", json!({"name": "A"})).await;
    let bot = made.json["id"].as_i64().unwrap();
    let args = json!({"method": "GET", "path": "/api/settings?bot=1"});
    let out = call(&state, bot, args).await;
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(super::with_query(" bots?x=1 "), "/bots?x=1");
    assert_eq!(super::with_query("/api/bots"), "/bots");
}
