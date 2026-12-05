//! A scheduled workflow's timer through HTTP: pause, go on, and when it runs
//! next (FR-sch-9; the calendar of #131 reads these).

#[cfg(test)]
#[path = "flows/schedule_tests.rs"]
pub(crate) mod tests;

use std::sync::Arc;

use anybot_flows::{Clock, Graph, Invalid, JOB_KIND, SystemClock, Timer, Zone};
use axum::extract::{Path, State};
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{Value, json};

use super::flows::flow_error;
use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/flows/{id}/pause", post(pause))
        .route("/flows/{id}/resume", post(resume))
}

/// The timer on the computer's clock.
pub(crate) fn timer(state: &AppState) -> Timer {
    Timer::new(state.flows().clone(), Arc::new(SystemClock))
}

/// When a scheduled workflow runs next and whether it is paused; `null`
/// for one that is not scheduled.
pub(crate) async fn schedule_view(state: &AppState, id: i64) -> Result<Value, ApiError> {
    Ok(match state.db().job(JOB_KIND, id).await? {
        Some(j) => json!({ "next_ms": j.next_ms, "paused": j.paused_ms.is_some(),
                           "paused_why": j.paused_why, "last_ms": j.last_ms }),
        None => Value::Null,
    })
}

/// A time rule that would never come round is refused (FR-sch-3) — only
/// when it is new, so a once schedule that already ran can still be renamed.
pub(crate) fn never(new: &Graph, old: Option<&Graph>) -> Result<(), ApiError> {
    let Some((rule, _)) = new.schedule() else {
        return Ok(());
    };
    if old
        .and_then(Graph::schedule)
        .is_some_and(|(r, _)| r == rule)
    {
        return Ok(());
    }
    if rule.never(Zone::Here, SystemClock.now_ms()) {
        return Err(ApiError::bad(Invalid::RuleNever.code()));
    }
    Ok(())
}

async fn after(state: &AppState, id: i64) -> Result<Json<Value>, ApiError> {
    Ok(Json(json!({ "schedule": schedule_view(state, id).await? })))
}

async fn pause(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    timer(&state).pause(id).await.map_err(flow_error)?;
    after(&state, id).await
}

async fn resume(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    timer(&state).resume(id).await.map_err(flow_error)?;
    after(&state, id).await
}
