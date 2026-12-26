//! Tests of listing the external agent's `/` commands, with the fake agent program.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use super::agent::{add, fake};
use super::login;
use crate::test_support::Client;

/// A Bot on the fake agent started with `words`, and its conversation in a project; the project's folder too.
async fn talking(name: &str, words: &str) -> (Client, i64, i64, std::path::PathBuf) {
    let mut c = login(name).await;
    let p = add(&mut c, "claude", format!("{} {words}", fake())).await;
    let bot = c.post("/api/bots", json!({"name": "寫手"})).await.json["id"]
        .as_i64()
        .unwrap();
    let main = json!({"provider_id": p, "model": "default", "thinking": "auto"});
    let models = json!({ "main": main, "fallbacks": [] });
    let path = format!("/api/bots/{bot}/models");
    let r = c.send(Method::PUT, &path, Some(models), &[]).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let dir = anybot_store::scratch::path("agent-commands", name);
    std::fs::create_dir_all(&dir).unwrap();
    let made = c
        .post(
            &format!("/api/bots/{bot}/threads"),
            json!({ "project": dir }),
        )
        .await;
    let thread = made.json["id"].as_i64().unwrap();
    (c, p, thread, dir)
}

async fn listed(c: &mut Client, thread: i64) -> Value {
    let r = c
        .get(&format!("/api/threads/{thread}/agent-commands"))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    r.json
}

// INV-acp-3
#[tokio::test]
async fn the_menu_gets_the_agents_commands_without_the_closed_ones() {
    let (mut c, _, thread, _) = talking("agent_commands", "echo commands").await;
    let got = listed(&mut c, thread).await;
    assert_eq!(got["agent"], "Claude Code");
    let names: Vec<&str> = got["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["init", "security-review", "review"], "no /plugin");
    assert_eq!(got["commands"][1]["hint"], "[path]");
    let r = c.get("/api/threads/999999/agent-commands").await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_service_agent_that_failed_or_a_lost_project_lists_nothing() {
    let (mut c, p, thread, dir) = talking("agent_commands_none", "echo commands").await;
    std::fs::remove_dir_all(&dir).unwrap();
    let none = json!({ "agent": "", "commands": [] });
    assert_eq!(listed(&mut c, thread).await, none);
    assert!(!dir.exists(), "it is not made again");
    std::fs::create_dir_all(&dir).unwrap();
    c.db.record_agent_test(p, "missing", None, None)
        .await
        .unwrap();
    assert_eq!(listed(&mut c, thread).await, none);
}
