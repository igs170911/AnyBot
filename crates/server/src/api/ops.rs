//! `/api/threads/{id}/ops/*`: inspect and manually reconcile unfinished operations
//! after a crash or interruption (R-D, INV-op-5).

use anybot_store::{Event, NewEvent};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/threads/{id}/ops/unresolved", get(list_unresolved))
        .route("/threads/{id}/ops/reconcile", post(reconcile))
}

#[derive(Debug, Clone)]
struct UnresolvedOp {
    id: String,
    name: String,
    args: Value,
    turn_id: Option<i64>,
    started_seq: u64,
}

#[derive(Deserialize)]
struct ReconcileBody {
    id: String,
    resolution: String,
    note: Option<String>,
}

fn body_of(e: &Event) -> Value {
    serde_json::from_str(&e.data.body).unwrap_or(Value::Null)
}

fn id_of(e: &Event) -> Option<String> {
    body_of(e)
        .get("id")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn find_unresolved(events: &[Event]) -> Vec<UnresolvedOp> {
    let calls: Vec<&Event> = events
        .iter()
        .filter(|e| e.data.kind == "tool.call")
        .collect();
    let started: Vec<&Event> = events
        .iter()
        .filter(|e| e.data.kind == "tool.started")
        .collect();
    let finished: Vec<&Event> = events
        .iter()
        .filter(|e| e.data.kind == "tool.finished")
        .collect();
    let reconciled: Vec<&Event> = events
        .iter()
        .filter(|e| e.data.kind == "op.reconciled")
        .collect();

    let mut out = Vec::new();
    for call in calls {
        let Some(id) = id_of(call) else {
            continue;
        };
        let Some(start) = started
            .iter()
            .filter(|e| e.seq > call.seq && id_of(e).as_deref() == Some(id.as_str()))
            .map(|e| e.seq)
            .min()
        else {
            continue;
        };
        let has_end = finished
            .iter()
            .any(|e| e.seq > start && id_of(e).as_deref() == Some(id.as_str()));
        let has_reconcile = reconciled
            .iter()
            .any(|e| e.seq > start && id_of(e).as_deref() == Some(id.as_str()));
        if !has_end && !has_reconcile {
            let body = body_of(call);
            out.push(UnresolvedOp {
                id,
                name: body
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                args: body.get("args").cloned().unwrap_or(Value::Null),
                turn_id: call.data.turn_id,
                started_seq: start,
            });
        }
    }
    out
}

async fn require_thread(s: &AppState, thread_id: i64) -> Result<i64, ApiError> {
    let thread = s
        .db()
        .get_thread(thread_id)
        .await
        .map_err(|_| ApiError::internal())?
        .ok_or_else(|| ApiError::missing("not_found_thread"))?;
    Ok(thread.bot_id)
}

async fn list_unresolved(
    State(s): State<AppState>,
    Path(thread_id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    require_thread(&s, thread_id).await?;
    let events = s
        .db()
        .thread_history(thread_id)
        .await
        .map_err(|_| ApiError::internal())?;
    let items: Vec<Value> = find_unresolved(&events)
        .into_iter()
        .map(|op| {
            json!({
                "id": op.id,
                "name": op.name,
                "args": op.args,
                "turn_id": op.turn_id,
                "started_seq": op.started_seq,
            })
        })
        .collect();
    Ok(Json(json!({ "unresolved": items })))
}

async fn reconcile(
    State(s): State<AppState>,
    Path(thread_id): Path<i64>,
    Json(body): Json<ReconcileBody>,
) -> Result<Json<Value>, ApiError> {
    let bot_id = require_thread(&s, thread_id).await?;
    if !matches!(body.resolution.as_str(), "observed" | "not_run") {
        return Err(ApiError::bad_request(
            "resolution must be 'observed' or 'not_run'",
        ));
    }
    let events = s
        .db()
        .thread_history(thread_id)
        .await
        .map_err(|_| ApiError::internal())?;
    let unresolved = find_unresolved(&events);
    if !unresolved.iter().any(|op| op.id == body.id) {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "unresolved operation not found",
        ));
    }
    let mut payload = json!({
        "id": body.id,
        "resolution": body.resolution,
    });
    if let Some(note) = body.note.filter(|n| !n.is_empty()) {
        payload["note"] = json!(note);
    }
    let mut ev = NewEvent::new("op.reconciled", "user", payload.to_string());
    ev.thread_id = Some(thread_id);
    ev.bot_id = Some(bot_id);
    let seq = s.db().append(ev).await.map_err(|_| ApiError::internal())?;
    Ok(Json(json!({
        "seq": seq,
        "id": body.id,
        "resolution": body.resolution,
    })))
}

#[cfg(test)]
mod tests;
