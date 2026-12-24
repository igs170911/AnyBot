//! `/api/flows`: workflows, their pictures and kept versions (wiki 18).
//! Runs are in `flow_runs.rs`.

mod summary;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod tool_tests;

use anybot_flows::{Error as FlowError, Graph, Invalid, JOB_KIND};
use anybot_store::{Flow, FlowVersion};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;
use anybot_core::Zone;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/flows", get(list).post(create))
        .route("/flows/{id}", get(one).put(save).delete(remove))
        .route("/flows/{id}/versions", get(versions).post(keep))
        .route("/flows/{id}/versions/{v}/restore", post(restore))
        .route("/flows/{id}/restore", post(undelete))
        .merge(super::flow_hooks::routes())
        .merge(super::flow_watch::routes())
}

/// The answer for an engine refusal.
pub(crate) fn flow_error(e: FlowError) -> ApiError {
    match e {
        FlowError::Store(e) => e.into(),
        FlowError::Unreadable(_) => ApiError::bad("flow_bad_graph"),
        FlowError::Invalid(i) => invalid(&i),
        FlowError::NoFlow | FlowError::NoRun => ApiError::missing(e.code()),
        FlowError::AlreadyRunning | FlowError::QueueFull | FlowError::Wrong(_) => {
            ApiError::clash(e.code())
        }
        FlowError::Failed(ref why) => ApiError::bad(e.code()).with(&[("why", why)]),
        FlowError::NoSteps | FlowError::CannotTry | FlowError::NotScheduled => {
            ApiError::bad(e.code())
        }
    }
}

pub(crate) fn invalid(i: &Invalid) -> ApiError {
    match i {
        Invalid::SameNumber(id) | Invalid::NoSuchCard(id) => {
            ApiError::bad(i.code()).with(&[("id", &id.to_string())])
        }
        Invalid::RuleTooOften(n) | Invalid::RuleEvery(n) => {
            ApiError::bad(i.code()).with(&[("n", &n.to_string())])
        }
        _ => ApiError::bad(i.code()),
    }
}

fn missing() -> ApiError {
    ApiError::missing("flow_not_found")
}

fn view(f: &Flow) -> Value {
    let graph: Value = serde_json::from_str(&f.graph).unwrap_or(Value::Null);
    json!({ "id": f.id, "name": f.name, "graph": graph,
            "created_ms": f.created_ms, "updated_ms": f.updated_ms })
}

fn version_view(v: &FlowVersion) -> Value {
    json!({ "id": v.id, "at_ms": v.at_ms, "name": v.name, "reason": v.reason })
}

/// A picture sent by the web, checked against the rules (FR-wf-4, 11).
fn checked(graph: Option<Value>, old: Option<&Flow>, zone: Zone) -> Result<String, ApiError> {
    let g: Graph = match graph {
        Some(v) => serde_json::from_value(v).map_err(|_| ApiError::bad("flow_bad_graph"))?,
        None => Graph::new(),
    };
    g.check().map_err(|e| invalid(&e))?;
    let old: Option<Graph> = old.and_then(|f| serde_json::from_str(&f.graph).ok());
    super::flow_schedule::never(&g, old.as_ref(), zone)?;
    serde_json::to_string(&g).map_err(|_| ApiError::internal())
}

fn name_of(name: &str) -> Result<String, ApiError> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 60 || n.contains(['\n', '\r']) {
        return Err(ApiError::bad("flow_bad_name"));
    }
    Ok(n.to_owned())
}

async fn list(
    State(state): State<AppState>,
    Query(query): Query<summary::ListQuery>,
) -> Result<Json<Value>, ApiError> {
    let flows = state.db().list_flows().await?;
    let jobs = state.db().jobs(JOB_KIND).await?;
    let runs = state.db().latest_flow_runs().await?;
    Ok(Json(summary::list_response(&flows, &jobs, &runs, &query)))
}

#[derive(Deserialize)]
struct Body {
    name: String,
    graph: Option<Value>,
}

async fn create(
    State(state): State<AppState>,
    Json(b): Json<Body>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let graph = checked(b.graph, None, anybot_tools::zone(state.db()).await)?;
    let f = state.db().create_flow(&name_of(&b.name)?, &graph).await?;
    Ok((StatusCode::CREATED, Json(view(&f))))
}

async fn one(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Json<Value>, ApiError> {
    let f = state.db().get_flow(id).await?.ok_or_else(missing)?;
    let mut v = view(&f);
    v["schedule"] = super::flow_schedule::schedule_view(&state, id).await?;
    Ok(Json(v))
}

async fn save(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(b): Json<Body>,
) -> Result<Json<Value>, ApiError> {
    let old = state.db().get_flow(id).await?;
    let graph = checked(b.graph, old.as_ref(), anybot_tools::zone(state.db()).await)?;
    let f = state.db().save_flow(id, &name_of(&b.name)?, &graph).await?;
    Ok(Json(view(&f.ok_or_else(missing)?)))
}

async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    if !state.db().delete_flow(id).await? {
        return Err(missing());
    }
    Ok(StatusCode::NO_CONTENT)
}

/// 「復原」 right after a delete, the same as a Bot's.
async fn undelete(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    if !state.db().undelete_flow(id).await? {
        return Err(missing());
    }
    let f = state.db().get_flow(id).await?.ok_or_else(missing)?;
    Ok(Json(view(&f)))
}

async fn versions(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    state.db().get_flow(id).await?.ok_or_else(missing)?;
    let vs = state.db().flow_versions(id).await?;
    let views: Vec<Value> = vs.iter().map(version_view).collect();
    Ok(Json(json!({ "versions": views })))
}

#[derive(Deserialize)]
struct KeepBody {
    reason: String,
}

/// The canvas keeps a version when the person stops for 20 s or closes it;
/// the workflow tool before each change (FR-wf-24).
async fn keep(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(b): Json<KeepBody>,
) -> Result<Json<Value>, ApiError> {
    if !matches!(b.reason.as_str(), "idle" | "closed" | "bot") {
        return Err(ApiError::bad("flow_bad_reason"));
    }
    let v = state.db().keep_flow_version(id, &b.reason).await?;
    Ok(Json(json!({ "id": v.ok_or_else(missing)? })))
}

async fn restore(
    State(state): State<AppState>,
    Path((id, v)): Path<(i64, i64)>,
) -> Result<Json<Value>, ApiError> {
    let f = state.db().restore_flow_version(id, v).await?;
    Ok(Json(view(&f.ok_or_else(missing)?)))
}
