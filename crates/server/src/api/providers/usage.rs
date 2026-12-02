//! `/api/providers/:id/usage`: the subscription allowance of an external
//! agent (asked for on demand) and what AnyBot recorded this week.

use anybot_core::coded;
use anybot_store::Provider;
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::not_found;
use crate::error::ApiError;
use crate::state::AppState;

/// A refresh within this long of the last result gives the last result.
const THROTTLE_MS: i64 = 60_000;
const WEEK_MS: i64 = 7 * 86_400_000;

#[derive(Deserialize)]
pub(super) struct Since {
    /// Start of the period to count, from the page (it knows the local
    /// time zone; the server reads no environment). Default: 7 days ago.
    since_ms: Option<i64>,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0))
}

/// An OpenRouter service (its address names it): it can say what credit is left.
fn is_openrouter(p: &Provider) -> bool {
    p.mode != "agent" && p.base_url.to_ascii_lowercase().contains("openrouter")
}

/// Whether this service can say how much of its subscription or credit is left.
fn supported(p: &Provider) -> bool {
    is_openrouter(p)
        || (p.mode == "agent"
            && p.agent_kind
                .as_deref()
                .and_then(anybot_core::agent_kind)
                .is_some_and(|k| k.usage_command.is_some()))
}

/// OpenRouter's credit as one row of the plan: used part as the bar, what is
/// left as the words at the end.
fn credit_rows(c: &anybot_provider::Credit) -> Value {
    let percent = (c.total > 0.0).then(|| (c.used / c.total * 10_000.0).round() / 100.0);
    let severity = match percent {
        _ if c.left() <= 0.0 => "critical",
        Some(p) if p >= 90.0 => "warning",
        _ => "normal",
    };
    let left = format!("${:.2}", c.left());
    json!([{ "label": coded("plan_credit", &[]), "used_percent": percent,
        "resets_at_ms": null, "reset_text": coded("plan_credit_left", &[("left", &left)]),
        "severity": severity }])
}

/// Ask the service for its allowance: the agent's usage command, or the
/// credit call of OpenRouter. Returns the rows and the agent's own words.
async fn fetch(state: &AppState, p: &Provider) -> Result<(Value, Option<String>), ApiError> {
    let bad = |m: String| ApiError::new(StatusCode::BAD_GATEWAY, m);
    if is_openrouter(p) {
        let service = super::clients::saved_client(state, p)
            .await
            .map_err(|e| bad(e.message))?;
        let credit = service.credit().await.map_err(|e| bad(e.message))?;
        return Ok((credit_rows(&credit), None));
    }
    let acp = super::agent::client(state.db(), state.acp(), p)
        .await
        .map_err(|e| bad(e.message))?;
    let plan = acp.plan().await.map_err(|e| bad(e.message))?;
    let rows = serde_json::to_value(&plan.rows).map_err(|_| ApiError::internal())?;
    Ok((rows, plan.text))
}

/// The stored allowance as `{rows, text, at_ms}`, or null. Readings a chat
/// left behind (one object per limit kind, no percentage in practice) become
/// rows that carry only the state.
pub(super) fn plan_view(raw: Option<&Value>) -> Value {
    let Some(raw) = raw else {
        return Value::Null;
    };
    if raw.get("rows").is_some() {
        return raw.clone();
    }
    let known = [
        ("five_hour", coded("plan_5h", &[])),
        ("seven_day", coded("plan_week_all", &[])),
        (
            "seven_day_opus",
            coded("plan_week_scoped", &[("part", "Opus")]),
        ),
        (
            "seven_day_sonnet",
            coded("plan_week_scoped", &[("part", "Sonnet")]),
        ),
    ];
    let empty = Map::new();
    let all = raw.as_object().unwrap_or(&empty);
    let mut at = 0;
    let rows: Vec<Value> = known
        .iter()
        .filter_map(|(kind, label)| {
            let r = all.get(*kind)?;
            at = at.max(r["at_ms"].as_i64().unwrap_or(0));
            let severity = match r["status"].as_str() {
                Some("rejected") => "critical",
                Some("allowed_warning") => "warning",
                _ => "normal",
            };
            Some(json!({ "label": label, "used_percent": r["percent"],
                "resets_at_ms": r["resets_at_ms"], "reset_text": null,
                "severity": severity }))
        })
        .collect();
    if rows.is_empty() {
        return Value::Null;
    }
    json!({ "rows": rows, "text": null, "at_ms": at })
}

async fn answer(
    state: &AppState,
    p: &Provider,
    since: Option<i64>,
) -> Result<Json<Value>, ApiError> {
    let since = since.unwrap_or_else(|| now_ms() - WEEK_MS);
    let week = state.db().model_use_since(p.id, since).await?;
    Ok(Json(json!({
        "plan": plan_view(p.plan.as_ref()),
        "plan_supported": supported(p),
        "week": week.iter().map(|m| json!({
            "model": m.model, "calls": m.calls, "input": m.input, "output": m.output,
        })).collect::<Vec<_>>(),
    })))
}

pub(super) async fn get(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(q): Query<Since>,
) -> Result<Json<Value>, ApiError> {
    let p = state.db().get_provider(id).await?.ok_or_else(not_found)?;
    answer(&state, &p, q.since_ms).await
}

/// Really ask the agent, unless it was asked less than a minute ago.
pub(super) async fn refresh(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(q): Query<Since>,
) -> Result<Json<Value>, ApiError> {
    let mut p = state.db().get_provider(id).await?.ok_or_else(not_found)?;
    let fresh = p
        .plan
        .as_ref()
        .filter(|v| v.get("rows").is_some())
        .and_then(|v| v["at_ms"].as_i64())
        .is_some_and(|at| (0..THROTTLE_MS).contains(&(now_ms() - at)));
    if supported(&p) && !fresh {
        let (rows, text) = fetch(&state, &p).await?;
        state.db().set_plan(id, rows, text).await?;
        p = state.db().get_provider(id).await?.ok_or_else(not_found)?;
    }
    answer(&state, &p, q.since_ms).await
}

#[cfg(test)]
#[path = "usage_tests.rs"]
mod tests;
