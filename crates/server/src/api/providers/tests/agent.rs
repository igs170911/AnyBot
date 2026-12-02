//! Tests of external agents in the service API: the test button and trying
//! one, against the fake agent program (never a real one).

use std::path::PathBuf;
use std::sync::Once;

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::{login, put};
use crate::test_support::Client;

/// The fake agent program, built if it is not there yet.
pub(super) fn fake() -> String {
    static BUILD: Once = Once::new();
    let path: PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "../../target/debug/fake_acp_agent",
    ]
    .iter()
    .collect();
    // always build (a no-op when it is up to date): a binary left over from
    // before a change to the fake agent would answer the old way
    BUILD.call_once(|| {
        let status = std::process::Command::new(env!("CARGO"))
            .args([
                "build",
                "-q",
                "-p",
                "anybot-provider",
                "--bin",
                "fake_acp_agent",
            ])
            .status();
        assert!(
            status.is_ok_and(|s| s.success()),
            "could not build the fake agent"
        );
    });
    path.to_string_lossy().into_owned()
}

pub(super) async fn add(c: &mut Client, kind: &str, launch: String) -> i64 {
    let r = c
        .post(
            "/api/providers",
            json!({"mode": "agent", "agent_kind": kind, "launch": launch}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    r.json["id"].as_i64().unwrap()
}

async fn test(c: &mut Client, id: i64) -> Value {
    let r = c
        .post(&format!("/api/providers/{id}/test"), json!({}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    r.json
}

pub(super) async fn stored(c: &mut Client, id: i64) -> Value {
    let all = c.get("/api/providers").await.json;
    all["providers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == id)
        .cloned()
        .unwrap()
}

// FR-prov-14
#[tokio::test]
async fn test_button_says_missing_when_the_command_is_not_installed() {
    let mut c = login("agent_missing").await;
    let id = add(&mut c, "claude", "no-such-agent-xyz --acp".into()).await;
    let r = test(&mut c, id).await;
    assert_eq!(
        (r["state"].as_str(), r["level"].as_str()),
        (Some("missing"), Some("C"))
    );
    assert!(r["message"].as_str().unwrap().contains("no-such-agent-xyz"));
    assert_eq!(stored(&mut c, id).await["last_test_ok"], false);
}

// FR-prov-18
#[tokio::test]
async fn test_button_says_login_with_the_login_command() {
    let mut c = login("agent_login").await;
    let id = add(&mut c, "claude", format!("{} login", fake())).await;
    let r = test(&mut c, id).await;
    assert_eq!(r["state"], "login");
    assert_eq!(
        anybot_core::flat(r["message"].as_str().unwrap()),
        "agent_login(login=claude auth login, name=Claude Code)"
    );
}

// FR-prov-18
#[tokio::test]
async fn test_button_says_ok_and_keeps_the_models() {
    let mut c = login("agent_ok").await;
    let id = add(&mut c, "codex", format!("{} models", fake())).await;
    let r = test(&mut c, id).await;
    assert_eq!(
        (r["state"].as_str(), r["agent"].as_str()),
        (Some("ok"), Some("Fake Agent 1.0"))
    );
    let p = stored(&mut c, id).await;
    assert_eq!(p["last_test_ok"], true);
    assert_eq!(p["models"], json!(["default", "m-a", "m-b"]));
    assert_eq!(p["locality"], "cloud");
    assert_eq!(
        (r["level"].as_str(), p["level"].as_str()),
        (Some("C"), Some("C"))
    );
    assert_eq!(p["test_message"], Value::Null);
}

#[tokio::test]
async fn an_agent_that_takes_mcp_servers_is_level_b() {
    let mut c = login("agent_level_b").await;
    let id = add(&mut c, "codex", format!("{} mcp", fake())).await;
    let r = test(&mut c, id).await;
    assert_eq!(
        (r["state"].as_str(), r["level"].as_str()),
        (Some("ok"), Some("B"))
    );
    let p = stored(&mut c, id).await;
    assert_eq!(
        (p["level"].as_str(), p["test_message"].clone()),
        (Some("B"), Value::Null)
    );
}

// FR-prov-15
#[tokio::test]
async fn an_agent_that_uses_the_client_files_and_terminal_is_level_a() {
    let mut c = login("agent_level_a").await;
    let id = add(&mut c, "codex", format!("{} aclient", fake())).await;
    let r = test(&mut c, id).await;
    assert_eq!(
        (r["state"].as_str(), r["level"].as_str()),
        (Some("ok"), Some("A"))
    );
    let p = stored(&mut c, id).await;
    assert_eq!(p["level"].as_str(), Some("A"));
}

#[tokio::test]
async fn trying_an_agent_streams_its_answer() {
    let mut c = login("agent_try").await;
    let id = add(&mut c, "gemini", fake()).await;
    let r = c
        .post(
            &format!("/api/providers/{id}/try"),
            json!({"model": "default", "text": "嗨"}),
        )
        .await;
    let texts: Vec<String> = r
        .text
        .lines()
        .filter_map(|l| l.strip_prefix("data:"))
        .filter_map(|d| serde_json::from_str::<Value>(d.trim()).ok())
        .filter(|e| e["type"] == "text_delta")
        .map(|e| e["text"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(texts, ["one", " two", " three"]);
}

#[tokio::test]
async fn providers_list_carries_the_plan_allowance() {
    let mut c = login("agent_plan").await;
    let id = add(&mut c, "claude", fake()).await;
    assert_eq!(stored(&mut c, id).await["plan"], Value::Null);
    let r = anybot_store::PlanReading {
        kind: "five_hour".into(),
        percent: Some(32.0),
        resets_at_ms: Some(1_800_000_000_000_i64),
        status: "allowed_warning".into(),
    };
    assert!(c.db.record_plan_usage(id, r).await.unwrap());
    let p = stored(&mut c, id).await;
    // a reading from a chat becomes one row; with no percentage it shows state only
    assert_eq!(
        anybot_core::flat(p["plan"]["rows"][0]["label"].as_str().unwrap()),
        "plan_5h"
    );
    assert_eq!(p["plan"]["rows"][0]["used_percent"], 32.0);
    assert_eq!(p["plan"]["rows"][0]["severity"], "warning");
}

#[tokio::test]
async fn a_failed_agent_test_keeps_its_reason_across_reloads() {
    let mut c = login("agent_reason").await;
    let id = add(&mut c, "claude", format!("{} crash", fake())).await;
    let r = test(&mut c, id).await;
    assert_eq!(r["state"], "error");
    // the reason, with the end of the agent's stderr, is stored with the service
    let p = stored(&mut c, id).await;
    assert!(p["test_message"].as_str().unwrap().contains("boom"), "{p}");
    // a later pass clears it
    let r = put(
        &mut c,
        id,
        json!({"mode": "agent", "agent_kind": "claude", "launch": format!("{} models", fake())}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(test(&mut c, id).await["state"], "ok");
    assert_eq!(stored(&mut c, id).await["test_message"], Value::Null);
}
