//! `/api/tasks`: every Bot's tasks, one task's steps, and the usage page.

#[cfg(test)]
mod tests;

use anybot_store::{Redactor, Step, TaskFilter, TaskRow};
use axum::extract::{Path, Query, State};
use axum::http::header;
use axum::response::IntoResponse;
use axum::routing::{get, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

/// Tasks in a page when the client does not say.
const PAGE: u32 = 50;
const MAX_PAGE: u32 = 200;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/tasks", get(list))
        .route("/tasks/counts", get(counts))
        .route("/tasks/export", get(export))
        .route("/tasks/{id}", get(one))
        .route("/usage", get(usage))
        .route("/usage/prices", get(prices))
        .route("/usage/prices/{id}", put(set_price))
}

/// What the page may show: secrets hidden (NFR-act-6).
async fn masker(state: &AppState) -> impl Fn(&str) -> String + use<> {
    let r: Option<std::sync::Arc<Redactor>> = state.vault().redactor(state.db()).await.ok();
    move |s: &str| r.as_ref().map_or_else(|| s.to_owned(), |r| r.redact(s))
}

fn task_json(t: &TaskRow, mask: &impl Fn(&str) -> String) -> Value {
    json!({
        "id": t.id, "bot_id": t.bot_id, "thread_id": t.thread_id, "text": mask(&t.text),
        "started_ms": t.started_ms, "last_ms": t.last_ms, "ended_ms": t.ended_ms,
        "status": t.status, "stuck": t.stuck, "steps": t.steps, "reads": t.reads,
        "writes": t.writes, "runs": t.runs, "sends": t.sends, "failed": t.failed,
        "input": t.input, "output": t.output, "cost": t.cost, "model": t.model,
    })
}

fn step_json(s: &Step, mask: &impl Fn(&str) -> String) -> Value {
    json!({
        "seq": s.seq, "name": s.name, "kind": s.kind, "target": mask(&s.target),
        "outcome": s.outcome, "duration_ms": s.duration_ms, "excerpt": mask(&s.excerpt),
    })
}

#[derive(Deserialize)]
struct ListQuery {
    bot: Option<i64>,
    status: Option<String>,
    from: Option<i64>,
    to: Option<i64>,
    q: Option<String>,
    /// `rank:id` of the last task of the previous page.
    after: Option<String>,
    limit: Option<u32>,
}

fn filter_of(q: &ListQuery) -> TaskFilter {
    let after = q.after.as_deref().and_then(|a| {
        let (r, i) = a.split_once(':')?;
        Some((r.parse().ok()?, i.parse().ok()?))
    });
    TaskFilter {
        bot_id: q.bot,
        status: q.status.clone().filter(|s| !s.is_empty() && s != "all"),
        from_ms: q.from,
        to_ms: q.to,
        query: q.q.clone(),
        after,
    }
}

/// Most tasks one export holds.
const EXPORT_MAX: u32 = 1000;

/// The tasks the list would show (same filters) with their steps, as one JSON file (FR-act-18).
async fn export(
    State(state): State<AppState>,
    Query(q): Query<ListQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let rows = state
        .db()
        .list_tasks(
            TaskFilter {
                after: None,
                ..filter_of(&q)
            },
            EXPORT_MAX,
        )
        .await?;
    let mask = masker(&state).await;
    let mut tasks = Vec::new();
    for t in &rows {
        let steps: Vec<Value> = match state.db().task_detail(t.id).await? {
            Some(d) => d.steps.iter().map(|s| step_json(s, &mask)).collect(),
            None => Vec::new(),
        };
        let mut task = task_json(t, &mask);
        task["step_list"] = Value::Array(steps);
        tasks.push(task);
    }
    let body = json!({ "tasks": tasks }).to_string();
    Ok((
        [
            (header::CONTENT_TYPE, "application/json"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"anybot-activity.json\"",
            ),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    ))
}

async fn list(
    State(state): State<AppState>,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, ApiError> {
    let filter = filter_of(&q);
    let limit = q.limit.unwrap_or(PAGE).clamp(1, MAX_PAGE);
    let rows = state.db().list_tasks(filter, limit).await?;
    let mask = masker(&state).await;
    let next = (rows.len() == limit as usize)
        .then(|| rows.last().map(|t| format!("{}:{}", t.rank, t.id)))
        .flatten();
    let tasks: Vec<Value> = rows.iter().map(|t| task_json(t, &mask)).collect();
    Ok(Json(json!({ "tasks": tasks, "next": next })))
}

async fn counts(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let (waiting, running) = state.db().task_counts().await?;
    Ok(Json(json!({ "waiting": waiting, "running": running })))
}

async fn one(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Json<Value>, ApiError> {
    let d = state
        .db()
        .task_detail(id)
        .await?
        .ok_or_else(|| ApiError::missing("not_found_task"))?;
    let mask = masker(&state).await;
    let steps: Vec<Value> = d.steps.iter().map(|s| step_json(s, &mask)).collect();
    Ok(Json(json!({
        "task": task_json(&d.task, &mask), "steps": steps, "truncated": d.truncated,
    })))
}

#[derive(Deserialize)]
struct UsageQuery {
    from: Option<i64>,
    to: Option<i64>,
    /// Minutes east of UTC of the viewer.
    tz: Option<i64>,
}

async fn usage(
    State(state): State<AppState>,
    Query(q): Query<UsageQuery>,
) -> Result<Json<Value>, ApiError> {
    let r = state
        .db()
        .usage_report(
            q.from.unwrap_or(0),
            q.to.unwrap_or(i64::MAX / 2),
            q.tz.unwrap_or(0).clamp(-24 * 60, 24 * 60),
        )
        .await?;
    let days: Vec<Value> = r
        .days
        .iter()
        .map(|d| {
            json!({
                "day": d.day, "bot_id": d.bot_id, "calls": d.calls, "input": d.input,
                "output": d.output, "cache_read": d.cache_read, "cache_write": d.cache_write,
                "cost": d.cost, "unpriced": d.unpriced,
            })
        })
        .collect();
    let tools: Vec<Value> = r
        .tools
        .iter()
        .map(|t| json!({ "bot_id": t.bot_id, "tool": t.tool, "n": t.n }))
        .collect();
    Ok(Json(json!({ "days": days, "tools": tools })))
}

/// Every service with the price set for it (per million tokens).
async fn prices(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let set = state.db().provider_prices().await?;
    let list: Vec<Value> = state
        .db()
        .list_providers()
        .await?
        .iter()
        .map(|p| {
            let price = set.iter().find(|(id, _, _)| *id == p.id);
            json!({
                "provider_id": p.id, "name": p.name,
                "price_in": price.and_then(|x| x.1), "price_out": price.and_then(|x| x.2),
            })
        })
        .collect();
    Ok(Json(json!({ "prices": list })))
}

#[derive(Deserialize)]
struct PriceBody {
    price_in: Option<f64>,
    price_out: Option<f64>,
}

async fn set_price(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(b): Json<PriceBody>,
) -> Result<Json<Value>, ApiError> {
    let ok = |p: Option<f64>| p.is_none_or(|v| v.is_finite() && (0.0..=1_000_000.0).contains(&v));
    if !ok(b.price_in) || !ok(b.price_out) {
        return Err(ApiError::bad("price_bad"));
    }
    if state.db().get_provider(id).await?.is_none() {
        return Err(ApiError::missing("not_found_provider"));
    }
    state
        .db()
        .set_provider_price(id, b.price_in, b.price_out)
        .await?;
    Ok(Json(json!({ "ok": true })))
}
