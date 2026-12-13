//! `/api/governance/*`: evidence-driven reflection summary (M6 R-8) and
//! offline rule ablation evaluation with hard-rule protection (M6 R-9, INV-ablation-2).

use anybot_core::rule_ablation::{
    AblationEvidence, AblationVerdict, MIN_ABLATION_SAMPLES, ReplayCase, ReplayPlan, RuleTier,
    evaluate_ablation, replay_ablation,
};
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/governance/ablation/evaluate", post(evaluate))
        .route("/governance/ablation/replay", post(replay))
        .route("/governance/evidence/summary", get(evidence_summary))
}

#[derive(Deserialize)]
struct EvalBody {
    rule_id: u64,
    tier: String,
    sample_size: u32,
    critical_regressions: u32,
    verified_baseline: u32,
    verified_without_rule: u32,
}

#[derive(Deserialize)]
struct SummaryQuery {
    thread: i64,
}

fn parse_tier(s: &str) -> Result<RuleTier, ApiError> {
    match s {
        "hard" => Ok(RuleTier::Hard),
        "soft" => Ok(RuleTier::Soft),
        "observe" => Ok(RuleTier::Observe),
        _ => Err(ApiError::bad_request("tier must be hard, soft, or observe")),
    }
}

async fn evaluate(Json(body): Json<EvalBody>) -> Result<Json<Value>, ApiError> {
    let tier = parse_tier(&body.tier)?;
    let ev = AblationEvidence {
        rule_id: body.rule_id,
        tier,
        sample_size: body.sample_size,
        critical_regressions: body.critical_regressions,
        verified_baseline: body.verified_baseline,
        verified_without_rule: body.verified_without_rule,
    };
    let verdict = evaluate_ablation(ev)
        .map_err(|err| ApiError::new(StatusCode::FORBIDDEN, err.to_string()))?;
    let label = match verdict {
        AblationVerdict::RemovalCandidate => "removal_candidate",
        AblationVerdict::Keep => "keep",
    };
    Ok(Json(json!({
        "rule_id": body.rule_id,
        "verdict": label,
        "min_samples": MIN_ABLATION_SAMPLES,
        "requires_review": true,
    })))
}

#[derive(Deserialize)]
struct ReplayCaseBody {
    case_id: String,
    baseline_verified: bool,
    variant_verified: bool,
    #[serde(default)]
    critical_regression: bool,
    #[serde(default)]
    baseline_tokens: u64,
    #[serde(default)]
    variant_tokens: u64,
    #[serde(default)]
    holdout: bool,
}

#[derive(Deserialize)]
struct ReplayBody {
    rule_id: u64,
    tier: String,
    cases: Vec<ReplayCaseBody>,
}

async fn replay(Json(body): Json<ReplayBody>) -> Result<Json<Value>, ApiError> {
    let tier = parse_tier(&body.tier)?;
    let plan = ReplayPlan {
        rule_id: body.rule_id,
        tier,
        cases: body
            .cases
            .into_iter()
            .map(|c| ReplayCase {
                case_id: c.case_id,
                baseline_verified: c.baseline_verified,
                variant_verified: c.variant_verified,
                critical_regression: c.critical_regression,
                baseline_tokens: c.baseline_tokens,
                variant_tokens: c.variant_tokens,
                holdout: c.holdout,
            })
            .collect(),
    };
    let rep = replay_ablation(&plan)
        .map_err(|err| ApiError::new(StatusCode::FORBIDDEN, err.to_string()))?;
    let verdict = match rep.verdict {
        AblationVerdict::RemovalCandidate => "removal_candidate",
        AblationVerdict::Keep => "keep",
    };
    Ok(Json(json!({
        "rule_id": rep.rule_id,
        "sample_size": rep.sample_size,
        "holdout_size": rep.holdout_size,
        "critical_regressions": rep.critical_regressions,
        "verified_baseline": rep.verified_baseline,
        "verified_without_rule": rep.verified_without_rule,
        "token_delta": rep.token_delta,
        "verdict": verdict,
        "requires_review": rep.requires_review,
    })))
}

#[derive(Default)]
struct EvidenceCounts {
    turns_done: u64,
    turns_failed: u64,
    tools_done: u64,
    tools_failed: u64,
    tools_denied: u64,
    tools_unknown: u64,
    gate_r0: u64,
    gate_r1: u64,
    gate_r2: u64,
    gate_r3: u64,
    presentation_rendered: u64,
    presentation_fallback: u64,
}

impl EvidenceCounts {
    fn record(&mut self, kind: &str, body: &Value) {
        match kind {
            "turn.ended" => match body.get("reason").and_then(Value::as_str) {
                Some("done") => self.turns_done += 1,
                _ => self.turns_failed += 1,
            },
            "tool.finished" => match body.get("outcome").and_then(Value::as_str) {
                Some("done") => self.tools_done += 1,
                Some("denied") => self.tools_denied += 1,
                Some("unknown") => self.tools_unknown += 1,
                _ => self.tools_failed += 1,
            },
            "gate.decided" => match body.get("risk").and_then(Value::as_str) {
                Some("R0") => self.gate_r0 += 1,
                Some("R1") => self.gate_r1 += 1,
                Some("R2") => self.gate_r2 += 1,
                Some("R3") => self.gate_r3 += 1,
                _ => {}
            },
            "presentation.rendered" => self.presentation_rendered += 1,
            "presentation.fallback" => self.presentation_fallback += 1,
            _ => {}
        }
    }
}

async fn evidence_summary(
    State(s): State<AppState>,
    Query(q): Query<SummaryQuery>,
) -> Result<Json<Value>, ApiError> {
    s.db()
        .get_thread(q.thread)
        .await
        .map_err(|_| ApiError::internal())?
        .ok_or_else(|| ApiError::missing("not_found_thread"))?;
    let events = s
        .db()
        .thread_history(q.thread)
        .await
        .map_err(|_| ApiError::internal())?;
    let mut counts = EvidenceCounts::default();
    for ev in &events {
        if let Ok(body) = serde_json::from_str::<Value>(&ev.data.body) {
            counts.record(&ev.data.kind, &body);
        }
    }
    Ok(Json(json!({
        "thread_id": q.thread,
        "turns": { "done": counts.turns_done, "failed": counts.turns_failed },
        "tools": {
            "done": counts.tools_done,
            "failed": counts.tools_failed,
            "denied": counts.tools_denied,
            "unknown": counts.tools_unknown,
        },
        "gate_risk": {
            "R0": counts.gate_r0,
            "R1": counts.gate_r1,
            "R2": counts.gate_r2,
            "R3": counts.gate_r3,
        },
        "presentation": {
            "rendered": counts.presentation_rendered,
            "fallback": counts.presentation_fallback,
        },
    })))
}

#[cfg(test)]
mod tests;
