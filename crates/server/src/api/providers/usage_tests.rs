//! Tests of the usage answer: how stored readings turn into rows, who can be asked, and the throttle.

use anybot_store::{NewProvider, PlanReading};

use super::*;
use crate::test_support::Client;

fn flat_labels(plan: &Value) -> Vec<String> {
    plan["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| anybot_core::flat(r["label"].as_str().unwrap()))
        .collect()
}

fn provider(mode: &str, kind: Option<&str>) -> Provider {
    Provider {
        id: 1,
        name: "p".into(),
        protocol: "acp".into(),
        base_url: String::new(),
        mode: mode.into(),
        agent_kind: kind.map(str::to_owned),
        launch: None,
        test_state: None,
        test_message: None,
        key_secret_id: None,
        models: Vec::new(),
        last_test_ok: None,
        created_ms: 0,
        plan: None,
    }
}

async fn login(name: &str) -> Client {
    let mut c = Client::fresh(name);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

async fn add_agent(c: &Client, kind: &str, launch: &str) -> i64 {
    let new = NewProvider {
        name: kind.into(),
        protocol: "acp".into(),
        base_url: String::new(),
        mode: "agent".into(),
        agent_kind: Some(kind.into()),
        launch: Some(launch.into()),
    };
    c.db.add_provider(new).await.unwrap().id
}

#[test]
fn no_stored_allowance_is_null() {
    assert_eq!(plan_view(None), Value::Null);
    assert_eq!(plan_view(Some(&json!({}))), Value::Null);
    assert_eq!(
        plan_view(Some(&json!({"unknown_kind": {"percent": 1}}))),
        Value::Null
    );
    assert_eq!(plan_view(Some(&json!("text"))), Value::Null);
}

#[test]
fn a_stored_answer_with_rows_is_passed_on_as_it_is() {
    let stored = json!({"rows": [{"label": "x"}], "text": null, "at_ms": 5});
    assert_eq!(plan_view(Some(&stored)), stored);
}

#[test]
fn readings_from_a_chat_become_rows_in_a_fixed_order_with_a_severity() {
    let raw = json!({
        "seven_day_sonnet": {"status": "allowed", "percent": 5.0, "at_ms": 30},
        "five_hour": {"status": "rejected", "percent": 100.0, "at_ms": 10, "resets_at_ms": 99},
        "seven_day": {"status": "allowed_warning", "percent": 80.0, "at_ms": 20},
    });
    let view = plan_view(Some(&raw));
    assert_eq!(
        flat_labels(&view),
        ["plan_5h", "plan_week_all", "plan_week_scoped(part=Sonnet)"]
    );
    let severities: Vec<&str> = view["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["severity"].as_str().unwrap())
        .collect();
    assert_eq!(severities, ["critical", "warning", "normal"]);
    assert_eq!(view["rows"][0]["resets_at_ms"], 99);
    assert_eq!(view["rows"][1]["used_percent"], 80.0);
    assert_eq!(view["at_ms"], 30, "the newest reading time");
    assert_eq!(view["text"], Value::Null);
}

#[test]
fn only_agents_with_a_usage_command_can_say_what_is_left() {
    assert!(supported(&provider("agent", Some("claude"))));
    assert!(!supported(&provider("agent", Some("gemini"))));
    assert!(!supported(&provider("agent", Some("no-such-kind"))));
    assert!(!supported(&provider("agent", None)));
    assert!(!supported(&provider("api", Some("claude"))));
}

#[test]
fn the_clock_is_after_2024() {
    assert!(now_ms() > 1_700_000_000_000);
}

#[tokio::test]
async fn the_answer_to_a_get_is_the_stored_state_without_asking_the_agent() {
    let mut c = login("usage-get").await;
    let id = add_agent(&c, "claude", "no-such-agent-xyz").await;
    let reading = PlanReading {
        kind: "five_hour".into(),
        percent: Some(10.0),
        resets_at_ms: None,
        status: "allowed".into(),
    };
    assert!(c.db.record_plan_usage(id, reading).await.unwrap());
    let r = c.get(&format!("/api/providers/{id}/usage")).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["plan_supported"], true);
    assert_eq!(flat_labels(&r.json["plan"]), ["plan_5h"]);
    assert_eq!(r.json["week"], json!([]));
}

#[tokio::test]
async fn asking_a_program_that_is_not_installed_is_a_bad_gateway_and_stores_nothing() {
    let mut c = login("usage-refresh-missing").await;
    let id = add_agent(&c, "claude", "no-such-agent-xyz --acp").await;
    let r = c
        .post(&format!("/api/providers/{id}/usage/refresh"), json!({}))
        .await;
    assert_eq!(r.status, StatusCode::BAD_GATEWAY, "{}", r.text);
    assert!(r.json["error"].as_str().is_some());
    let after = c.get(&format!("/api/providers/{id}/usage")).await;
    assert_eq!(after.json["plan"], Value::Null);
}

#[tokio::test]
async fn refreshing_a_kind_that_cannot_report_just_answers() {
    let mut c = login("usage-refresh-unsupported").await;
    let id = add_agent(&c, "gemini", "no-such-agent-xyz").await;
    let r = c
        .post(&format!("/api/providers/{id}/usage/refresh"), json!({}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        (&r.json["plan_supported"], &r.json["plan"]),
        (&json!(false), &Value::Null)
    );
    let none = c.post("/api/providers/999/usage/refresh", json!({})).await;
    assert_eq!(none.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_week_defaults_to_seven_days_back_and_follows_since_ms() {
    let mut c = login("usage-since").await;
    let id = add_agent(&c, "claude", "x").await;
    let body = json!({"provider_id": id, "model": "m", "input": 4, "output": 1});
    c.db.append(anybot_store::NewEvent::new(
        "model.call",
        "bot",
        body.to_string(),
    ))
    .await
    .unwrap();
    let base = format!("/api/providers/{id}/usage");
    assert_eq!(c.get(&base).await.json["week"][0]["calls"], 1);
    assert_eq!(
        c.get(&format!("{base}?since_ms=0")).await.json["week"][0]["input"],
        4
    );
    assert_eq!(
        c.get(&format!("{base}?since_ms={}", now_ms() + 60_000))
            .await
            .json["week"],
        json!([])
    );
}
