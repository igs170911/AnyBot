//! Tests of `/api/providers/:id/usage`, against the fake agent program.

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::agent::{add, fake, stored};
use super::{fake_service, login};
use crate::test_support::Client;

async fn usage(c: &mut Client, id: i64, query: &str) -> Value {
    let r = c.get(&format!("/api/providers/{id}/usage{query}")).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    r.json
}

async fn refresh(c: &mut Client, id: i64) -> Value {
    let path = format!("/api/providers/{id}/usage/refresh");
    let r = c.post(&path, json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    r.json
}

// FR-prov-24
#[tokio::test]
async fn refresh_asks_the_agent_and_a_second_press_within_a_minute_does_not() {
    let mut c = login("usage_refresh").await;
    let id = add(&mut c, "claude", format!("{} usage", fake())).await;
    assert_eq!(usage(&mut c, id, "").await["plan"], Value::Null);
    let first = refresh(&mut c, id).await;
    let labels: Vec<_> = first["plan"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| anybot_core::flat(r["label"].as_str().unwrap()))
        .collect();
    assert_eq!(
        labels,
        [
            "plan_5h",
            "plan_week_all",
            "plan_week_scoped(part=Opus)",
            "plan_week_scoped(part=Sonnet)"
        ]
    );
    assert_eq!(first["plan_supported"], true);
    let at = first["plan"]["at_ms"].as_i64().unwrap();
    assert!(at > 0);
    // within 60 seconds the last result comes back and no program is started
    let second = refresh(&mut c, id).await;
    assert_eq!(second["plan"]["at_ms"], at);
    assert_eq!(usage(&mut c, id, "").await["plan"]["at_ms"], at);
    assert_eq!(
        stored(&mut c, id).await["plan"]["rows"][2]["used_percent"],
        40.0
    );
}

#[tokio::test]
async fn unreadable_answer_keeps_the_text() {
    let mut c = login("usage_text").await;
    let id = add(&mut c, "codex", format!("{} usagetext", fake())).await;
    let r = refresh(&mut c, id).await;
    assert_eq!(r["plan"]["rows"], json!([]));
    assert_eq!(r["plan"]["text"], "Usage: plenty left, trust me");
}

#[tokio::test]
async fn kinds_without_a_usage_command_and_api_services_are_not_supported() {
    let mut c = login("usage_unsupported").await;
    let gemini = add(&mut c, "gemini", fake()).await;
    let r = refresh(&mut c, gemini).await;
    assert_eq!(
        (&r["plan_supported"], &r["plan"]),
        (&json!(false), &Value::Null)
    );
    let base = fake_service().await;
    let api = c
        .post(
            "/api/providers",
            json!({"name": "A", "protocol": "openai", "base_url": base}),
        )
        .await
        .json["id"]
        .as_i64()
        .unwrap();
    assert_eq!(usage(&mut c, api, "").await["plan_supported"], false);
    let missing = c.get("/api/providers/999/usage").await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn week_counts_only_calls_since_the_given_time() {
    let mut c = login("usage_week").await;
    let id = add(&mut c, "claude", fake()).await;
    let call = |model: &str, input: u64| {
        let body = json!({"provider_id": id, "model": model, "input": input, "output": 2});
        anybot_store::NewEvent::new("model.call", "bot", body.to_string())
    };
    c.db.append(call("opus", 100)).await.unwrap();
    c.db.append(call("opus", 50)).await.unwrap();
    c.db.append(call("sonnet", 7)).await.unwrap();
    let r = usage(&mut c, id, "").await;
    assert_eq!(
        r["week"],
        json!([
            {"model": "opus", "calls": 2, "input": 150, "output": 4},
            {"model": "sonnet", "calls": 1, "input": 7, "output": 2},
        ])
    );
    let future = usage(&mut c, id, "?since_ms=99999999999999").await;
    assert_eq!(future["week"], json!([]));
}

/// A fake OpenRouter: `/credits` needs a management key (refused), `/key`
/// answers; the address has "openrouter" in it, which is what names the service.
async fn fake_openrouter(left: f64) -> String {
    let key = json!({"data": {"limit": 20.0, "limit_remaining": left, "usage": 20.0 - left}});
    let app = axum::Router::new()
        .route(
            "/openrouter/v1/credits",
            axum::routing::get(|| async { (StatusCode::FORBIDDEN, axum::Json(json!({}))) }),
        )
        .route(
            "/openrouter/v1/key",
            axum::routing::get(move || {
                let key = key.clone();
                async move { axum::Json(key) }
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/openrouter/v1", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    base
}

// FR-prov-24
#[tokio::test]
async fn an_openrouter_service_shows_its_remaining_credit_as_a_plan_row() {
    let mut c = login("usage_openrouter").await;
    let base = fake_openrouter(5.0).await;
    let id = c
        .post(
            "/api/providers",
            json!({"name": "OpenRouter", "protocol": "openai", "base_url": base}),
        )
        .await
        .json["id"]
        .as_i64()
        .unwrap();
    let first = usage(&mut c, id, "").await;
    assert_eq!(
        (&first["plan_supported"], &first["plan"]),
        (&json!(true), &Value::Null)
    );
    let r = refresh(&mut c, id).await;
    let row = &r["plan"]["rows"][0];
    assert_eq!(
        anybot_core::flat(row["label"].as_str().unwrap()),
        "plan_credit"
    );
    assert_eq!(row["used_percent"], 75.0);
    assert_eq!(row["severity"], "normal");
    assert_eq!(
        anybot_core::flat(row["reset_text"].as_str().unwrap()),
        "plan_credit_left(left=$5.00)"
    );
}

#[tokio::test]
async fn used_up_credit_is_critical_and_an_unreachable_service_is_an_error() {
    let mut c = login("usage_openrouter_out").await;
    let base = fake_openrouter(0.0).await;
    let body = json!({"name": "OpenRouter", "protocol": "openai", "base_url": base});
    let id = c.post("/api/providers", body).await.json["id"]
        .as_i64()
        .unwrap();
    assert_eq!(
        refresh(&mut c, id).await["plan"]["rows"][0]["severity"],
        "critical"
    );
    let dead = json!({"name": "Gone", "protocol": "openai",
        "base_url": "http://127.0.0.1:9/openrouter/v1"});
    let gone = c.post("/api/providers", dead).await.json["id"]
        .as_i64()
        .unwrap();
    let path = format!("/api/providers/{gone}/usage/refresh");
    assert_eq!(
        c.post(&path, json!({})).await.status,
        StatusCode::BAD_GATEWAY
    );
}
