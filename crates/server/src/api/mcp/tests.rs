//! Tests of the MCP servers API against the fake MCP server program (never a real server).

use std::path::PathBuf;
use std::sync::Once;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::state::AppState;
use crate::test_support::{Client, temp_db, vault_of};

/// The fake MCP server program, built if it is not there yet.
pub(super) fn fake() -> String {
    static BUILD: Once = Once::new();
    let path: PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "../../target/debug/fake_mcp_server",
    ]
    .iter()
    .collect();
    BUILD.call_once(|| {
        let status = std::process::Command::new(env!("CARGO"))
            .args([
                "build",
                "-q",
                "-p",
                "anybot-mcp",
                "--bin",
                "fake_mcp_server",
            ])
            .status();
        assert!(
            status.is_ok_and(|s| s.success()),
            "could not build the fake MCP server"
        );
    });
    path.to_string_lossy().into_owned()
}

pub(super) async fn login(name: &str) -> (Client, AppState) {
    let db = temp_db(name);
    let state = AppState::new(db.clone(), vault_of(&db));
    let mut c = Client::with_state(db, state.clone());
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    (c, state)
}

pub(super) async fn bot(c: &mut Client, name: &str) -> i64 {
    c.post("/api/bots", json!({"name": name})).await.json["id"]
        .as_i64()
        .unwrap()
}

async fn add_fake(c: &mut Client, name: &str) -> Value {
    let body = json!({"name": name, "transport": "stdio", "command": fake()});
    let r = c.post("/api/mcp", body).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    r.json
}

async fn send(
    c: &mut Client,
    method: Method,
    path: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let r = c.send(method, path, body, &[]).await;
    (r.status, r.json)
}

async fn tool_names(state: &AppState, bot: i64) -> Vec<String> {
    let tools = state.agent().toolbox().offered(state.db(), bot).await;
    tools.iter().map(|t| t.name().to_owned()).collect()
}

#[tokio::test]
async fn the_api_needs_a_login() {
    let mut c = Client::fresh("mcp-login");
    assert_eq!(c.get("/api/mcp").await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_bad_request_is_refused_with_a_code() {
    let (mut c, _s) = login("mcp-bad").await;
    let bad_name = c
        .post(
            "/api/mcp",
            json!({"name": "a b", "transport": "stdio", "command": "x"}),
        )
        .await;
    assert_eq!(
        (bad_name.status, bad_name.json["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("mcp_bad_name"))
    );
    let none = c
        .post("/api/mcp", json!({"name": "a", "transport": "stdio"}))
        .await;
    assert_eq!(none.json["code"], "mcp_bad_config");
    let url = c
        .post(
            "/api/mcp",
            json!({"name": "a", "transport": "http", "url": "ftp://x"}),
        )
        .await;
    assert_eq!(url.json["code"], "mcp_bad_config");
    add_fake(&mut c, "fake").await;
    let again = c
        .post(
            "/api/mcp",
            json!({"name": "fake", "transport": "stdio", "command": "x"}),
        )
        .await;
    assert_eq!(
        (again.status, again.json["code"].as_str()),
        (StatusCode::CONFLICT, Some("mcp_name_taken"))
    );
    assert_eq!(again.json["params"]["name"], "fake");
    let ghost = c
        .post(
            "/api/mcp",
            json!({"name": "g", "transport": "stdio", "command": "x", "bots": [999]}),
        )
        .await;
    assert_eq!(
        (ghost.status, ghost.json["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("not_found_bot"))
    );
    let (s, j) = send(
        &mut c,
        Method::PATCH,
        "/api/mcp/99",
        Some(json!({"enabled": false})),
    )
    .await;
    assert_eq!(
        (s, j["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("not_found_mcp"))
    );
    let (s, _) = send(&mut c, Method::DELETE, "/api/mcp/99", None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = send(&mut c, Method::PUT, "/api/mcp/99/bots", Some(json!([]))).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let t = c.post("/api/mcp/99/test", json!({})).await;
    assert_eq!(t.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_server_is_added_tested_listed_changed_and_removed() {
    let (mut c, state) = login("mcp-crud").await;
    let b = bot(&mut c, "A").await;
    let made = add_fake(&mut c, "fake").await;
    let id = made["id"].as_i64().unwrap();
    assert_eq!(
        (made["status"]["state"].as_str(), made["enabled"].as_bool()),
        (Some("idle"), Some(true))
    );
    assert_eq!(made["bots"], json!([]));
    let t = c.post(&format!("/api/mcp/{id}/test"), json!({})).await;
    assert_eq!(t.status, StatusCode::OK, "{}", t.text);
    let tools = t.json["tools"].as_array().unwrap();
    let echo = tools
        .iter()
        .find(|x| x["name"] == "mcp__fake__echo")
        .unwrap();
    assert_eq!(echo["read_only"], true);
    assert!(
        echo["description"]
            .as_str()
            .unwrap()
            .contains("Say the text back")
    );
    let note = tools
        .iter()
        .find(|x| x["name"] == "mcp__fake__add_note")
        .unwrap();
    assert_eq!(note["read_only"], false);
    let (s, j) = send(
        &mut c,
        Method::PUT,
        &format!("/api/mcp/{id}/bots"),
        Some(json!([b])),
    )
    .await;
    assert_eq!((s, j), (StatusCode::OK, json!({"bots": [b]})));
    let list = c.get("/api/mcp").await.json;
    let row = &list["servers"][0];
    assert_eq!(
        (row["bots"].clone(), row["status"]["state"].as_str()),
        (json!([b]), Some("connected"))
    );
    assert_eq!(row["status"]["tools"].as_u64(), Some(tools.len() as u64));
    let (s, j) = send(
        &mut c,
        Method::PATCH,
        &format!("/api/mcp/{id}"),
        Some(json!({"enabled": false})),
    )
    .await;
    assert_eq!(
        (s, j["enabled"].as_bool(), j["status"]["state"].as_str()),
        (StatusCode::OK, Some(false), Some("idle"))
    );
    assert!(
        !tool_names(&state, b)
            .await
            .iter()
            .any(|n| n.starts_with("mcp__"))
    );
    let (s, _) = send(&mut c, Method::DELETE, &format!("/api/mcp/{id}"), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(c.get("/api/mcp").await.json["servers"], json!([]));
    let events = state.db().read_since(0, 1000).await.unwrap();
    assert!(
        events
            .iter()
            .filter(|e| e.data.kind == "mcp.changed")
            .count()
            >= 4
    );
}

// the Bot is offered the server's tools only while the server is on and the Bot is linked to it
#[tokio::test]
async fn a_linked_bot_is_offered_the_tools_and_an_unlinked_one_is_not() {
    let (mut c, state) = login("mcp-offered").await;
    let (a, other) = (bot(&mut c, "A").await, bot(&mut c, "B").await);
    let body = json!({"name": "fake", "transport": "stdio", "command": fake(), "bots": [a]});
    let r = c.post("/api/mcp", body).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let names = tool_names(&state, a).await;
    assert!(names.contains(&"mcp__fake__echo".to_owned()), "{names:?}");
    assert!(
        !tool_names(&state, other)
            .await
            .iter()
            .any(|n| n.starts_with("mcp__"))
    );
    let id = r.json["id"].as_i64().unwrap();
    send(
        &mut c,
        Method::PUT,
        &format!("/api/mcp/{id}/bots"),
        Some(json!({"bots": [other]})),
    )
    .await;
    assert!(
        !tool_names(&state, a)
            .await
            .iter()
            .any(|n| n.starts_with("mcp__"))
    );
    assert!(
        tool_names(&state, other)
            .await
            .contains(&"mcp__fake__echo".to_owned())
    );
}

#[tokio::test]
async fn a_server_that_cannot_be_reached_is_a_failure_the_list_shows() {
    let (mut c, _s) = login("mcp-failed").await;
    let body = json!({"name": "gone", "transport": "stdio", "command": "/nonexistent/anybot-mcp"});
    let id = c.post("/api/mcp", body).await.json["id"].as_i64().unwrap();
    let t = c.post(&format!("/api/mcp/{id}/test"), json!({})).await;
    assert_eq!(
        (t.status, t.json["code"].as_str()),
        (StatusCode::BAD_GATEWAY, Some("mcp_connect_failed"))
    );
    assert!(
        t.json["params"]["why"]
            .as_str()
            .is_some_and(|w| !w.is_empty())
    );
    let row = c.get("/api/mcp").await.json["servers"][0].clone();
    assert_eq!(row["status"]["state"], "failed");
    assert_eq!(row["status"]["code"], "mcp_connect_failed");
    assert!(row["status"]["error"].as_str().is_some());
}

#[tokio::test]
async fn a_secret_that_is_gone_is_a_bad_request_naming_it() {
    let (mut c, _s) = login("mcp-secret").await;
    let body = json!({"name": "s", "transport": "stdio", "command": fake(), "env": {"K": {"secret": 4242}}});
    let id = c.post("/api/mcp", body).await.json["id"].as_i64().unwrap();
    let t = c.post(&format!("/api/mcp/{id}/test"), json!({})).await;
    assert_eq!(
        (t.status, t.json["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("mcp_secret_unreadable"))
    );
    assert_eq!(t.json["params"]["id"], "4242");
}
