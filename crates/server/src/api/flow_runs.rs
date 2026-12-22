//! Runs of a workflow: start, the run log, stop, go on, try one card
//! (FR-wf-8, 10, 15 to 19).

#[cfg(test)]
#[path = "flows/ending_tests.rs"]
mod ending_tests;
#[cfg(test)]
#[path = "flows/real_tests.rs"]
pub(crate) mod real_tests;
#[cfg(test)]
#[path = "flows/run_tests.rs"]
pub(crate) mod tests;

use anybot_flows::By;
use anybot_store::{FlowRun, FlowStep};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::flows::flow_error;
use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/flows/{id}/run", post(run))
        .route("/flows/{id}/runs", get(runs))
        .route("/flows/{id}/nodes/{node}/try", post(try_card))
        .route("/flow-runs/{run}/stop", post(stop))
        .route("/flow-runs/{run}/continue", post(go_on))
        .route("/flow-runs/{run}/resume", post(resume))
}

fn step_view(s: &FlowStep) -> Value {
    let ms = s.started_ms.zip(s.ended_ms).map(|(a, b)| b - a);
    json!({ "node": s.node, "state": s.state, "output": s.output, "files": s.files,
            "thread_id": s.thread_id, "port": s.port, "why": s.why,
            "started_ms": s.started_ms, "ended_ms": s.ended_ms, "ms": ms })
}

fn run_view(r: &FlowRun, steps: &[FlowStep]) -> Value {
    let steps: Vec<Value> = steps.iter().map(step_view).collect();
    json!({ "id": r.id, "flow_id": r.flow_id, "by": r.by, "state": r.state, "why": r.why,
            "input": r.input, "created_ms": r.created_ms, "started_ms": r.started_ms,
            "ended_ms": r.ended_ms, "unchanged": r.unchanged, "steps": steps })
}

#[derive(Deserialize, Default)]
struct RunBody {
    #[serde(default)]
    input: String,
}

async fn run(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    body: Option<Json<RunBody>>,
) -> Result<Json<Value>, ApiError> {
    let input = body.map(|b| b.0.input).unwrap_or_default();
    let run = state
        .flows()
        .run(id, By::Manual, &input)
        .await
        .map_err(flow_error)?;
    Ok(Json(json!({ "run_id": run })))
}

#[derive(Deserialize)]
struct Page {
    before: Option<i64>,
    limit: Option<u32>,
}

/// The run log, newest first, a page at a time with no limit on how far back (FR-wf-19).
async fn runs(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(p): Query<Page>,
) -> Result<Json<Value>, ApiError> {
    let list = state
        .db()
        .flow_runs(id, p.before, p.limit.unwrap_or(20))
        .await?;
    let mut views = Vec::with_capacity(list.len());
    for r in &list {
        let steps = state.db().flow_steps(r.id).await?;
        views.push(run_view(r, &steps));
    }
    Ok(Json(json!({ "runs": views })))
}

async fn stop(
    State(state): State<AppState>,
    Path(run): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    state.flows().stop(run).await.map_err(flow_error)?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize, Default)]
struct GoOnBody {
    node: Option<u64>,
}

async fn go_on(
    State(state): State<AppState>,
    Path(run): Path<i64>,
    body: Option<Json<GoOnBody>>,
) -> Result<Json<Value>, ApiError> {
    let node = body.and_then(|b| b.0.node);
    state.flows().go_on(run, node).await.map_err(flow_error)?;
    Ok(Json(json!({ "ok": true })))
}

async fn resume(
    State(state): State<AppState>,
    Path(run): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    state.flows().resume(run).await.map_err(flow_error)?;
    Ok(Json(json!({ "ok": true })))
}

async fn try_card(
    State(state): State<AppState>,
    Path((id, node)): Path<(i64, u64)>,
) -> Result<Json<Value>, ApiError> {
    let (output, thread) = state.flows().try_card(id, node).await.map_err(flow_error)?;
    Ok(Json(json!({ "output": output, "thread_id": thread })))
}
