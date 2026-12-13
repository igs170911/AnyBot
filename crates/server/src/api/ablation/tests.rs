//! End-to-end HTTP tests for M6 evidence summary and rule ablation protection (INV-ablation-2).

use anybot_store::NewEvent;
use axum::http::StatusCode;
use serde_json::json;

use crate::test_support::Client;

async fn setup_client(name: &str) -> (Client, i64, i64) {
    let mut c = Client::fresh(name);
    c.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    let bot = c.post("/api/bots", json!({"name": "Gov Bot"})).await.json["id"]
        .as_i64()
        .unwrap();
    let thread = c.get(&format!("/api/bots/{bot}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    (c, bot, thread)
}

// INV-ablation-2
#[tokio::test]
async fn ablation_api_protects_hard_rules_and_evaluates_soft_rules_by_evidence() {
    let (mut c, _, _) = setup_client("ablation-eval").await;
    let hard = c
        .post(
            "/api/governance/ablation/evaluate",
            json!({
                "rule_id": 1,
                "tier": "hard",
                "sample_size": 100,
                "critical_regressions": 0,
                "verified_baseline": 80,
                "verified_without_rule": 90
            }),
        )
        .await;
    assert_eq!(hard.status, StatusCode::FORBIDDEN);

    let keep = c
        .post(
            "/api/governance/ablation/evaluate",
            json!({
                "rule_id": 2,
                "tier": "soft",
                "sample_size": 25,
                "critical_regressions": 1,
                "verified_baseline": 20,
                "verified_without_rule": 22
            }),
        )
        .await;
    assert_eq!(keep.status, StatusCode::OK);
    assert_eq!(keep.json["verdict"], "keep");

    let remove = c
        .post(
            "/api/governance/ablation/evaluate",
            json!({
                "rule_id": 3,
                "tier": "soft",
                "sample_size": 25,
                "critical_regressions": 0,
                "verified_baseline": 20,
                "verified_without_rule": 21
            }),
        )
        .await;
    assert_eq!(remove.status, StatusCode::OK);
    assert_eq!(remove.json["verdict"], "removal_candidate");
    assert_eq!(remove.json["requires_review"], true);
}

// INV-ablation-2
#[tokio::test]
async fn evidence_summary_aggregates_real_thread_events() {
    let (mut c, bot, thread) = setup_client("ablation-summary").await;
    for (kind, body) in [
        (
            "gate.decided",
            json!({
                "id": "c1", "tool": "shell", "mode": "rules", "why": "rule",
                "machine": "host", "results": [], "result": "allow", "by": "rule",
                "risk": "R2"
            }),
        ),
        (
            "tool.finished",
            json!({
                "id": "c1", "name": "shell", "outcome": "done", "text": "ok", "duration_ms": 4
            }),
        ),
        (
            "presentation.rendered",
            json!({"surface_id": "s1", "kind": "surface", "reason": "ok"}),
        ),
        (
            "turn.ended",
            json!({"reason": "done", "usage": {}, "steps": 1, "duration_ms": 12}),
        ),
    ] {
        let mut ev = NewEvent::new(kind, "bot", body.to_string());
        ev.bot_id = Some(bot);
        ev.thread_id = Some(thread);
        ev.turn_id = Some(1);
        c.db.append(ev).await.unwrap();
    }

    let res = c
        .get(&format!("/api/governance/evidence/summary?thread={thread}"))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json["turns"]["done"], 1);
    assert_eq!(res.json["tools"]["done"], 1);
    assert_eq!(res.json["gate_risk"]["R2"], 1);
    assert_eq!(res.json["presentation"]["rendered"], 1);
}

// INV-ablation-3
#[tokio::test]
async fn offline_ablation_replay_is_repeatable_and_blocks_hard_and_regressed_rules() {
    let (mut c, _bot, _thread) = setup_client("ablation-replay").await;
    let clean_cases: Vec<serde_json::Value> = (0..12)
        .map(|i| {
            json!({
                "case_id": format!("fx-{i}"),
                "baseline_verified": true,
                "variant_verified": true,
                "critical_regression": false,
                "baseline_tokens": 500,
                "variant_tokens": 420,
                "holdout": i >= 8
            })
        })
        .collect();

    let hard = c
        .post(
            "/api/governance/ablation/replay",
            json!({ "rule_id": 1, "tier": "hard", "cases": clean_cases }),
        )
        .await;
    assert_eq!(hard.status, StatusCode::FORBIDDEN);

    let r1 = c
        .post(
            "/api/governance/ablation/replay",
            json!({ "rule_id": 2, "tier": "soft", "cases": clean_cases }),
        )
        .await;
    let r2 = c
        .post(
            "/api/governance/ablation/replay",
            json!({ "rule_id": 2, "tier": "soft", "cases": clean_cases }),
        )
        .await;
    assert_eq!(r1.status, StatusCode::OK);
    assert_eq!(r1.json, r2.json);
    assert_eq!(r1.json["verdict"], "removal_candidate");
    assert_eq!(r1.json["holdout_size"], 4);
    assert_eq!(r1.json["requires_review"], true);
    assert_eq!(r1.json["token_delta"], -960);

    let mut reg_cases = clean_cases;
    reg_cases[9]["variant_verified"] = json!(false);
    let reg = c
        .post(
            "/api/governance/ablation/replay",
            json!({ "rule_id": 3, "tier": "soft", "cases": reg_cases }),
        )
        .await;
    assert_eq!(reg.status, StatusCode::OK);
    assert_eq!(reg.json["verdict"], "keep");
    assert_eq!(reg.json["critical_regressions"], 1);
}
