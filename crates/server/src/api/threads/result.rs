//! `/api/threads/{id}/steps/{seq}/result`: the whole result of one tool step, read when the step
//! is opened (a page of the conversation sends only the start of a long one).

use axum::extract::{Path, State};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

use super::not_found;
use crate::error::ApiError;
use crate::state::AppState;

pub(super) fn routes() -> Router<AppState> {
    Router::new().route("/threads/{id}/steps/{seq}/result", get(result))
}

/// The result of the tool call named at `seq`.
async fn result(
    State(state): State<AppState>,
    Path((id, seq)): Path<(i64, u64)>,
) -> Result<Json<Value>, ApiError> {
    let db = state.db();
    let calls = db.thread_events_of_kind(id, "tool.call", seq, seq).await?;
    let call = calls.first().ok_or_else(not_found)?;
    let call_id = field(&call.data.body, "id").ok_or_else(not_found)?;
    let upto = db.thread_last_seq(id).await?;
    let done = db
        .thread_events_of_kind(id, "tool.finished", seq, upto)
        .await?;
    let text = done
        .iter()
        .filter(|e| e.data.turn_id == call.data.turn_id)
        .find(|e| field(&e.data.body, "id").as_deref() == Some(call_id.as_str()))
        .and_then(|e| field(&e.data.body, "text"))
        .ok_or_else(not_found)?;
    Ok(Json(json!({ "result": text })))
}

/// A text field of an event's JSON body.
fn field(body: &str, key: &str) -> Option<String> {
    let v: Value = serde_json::from_str(body).ok()?;
    v.get(key).and_then(Value::as_str).map(str::to_owned)
}
