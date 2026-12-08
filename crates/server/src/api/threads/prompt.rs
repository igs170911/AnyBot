//! `/api/threads/{id}/steps/{seq}/prompt`: the whole prompt one step sent to the model (FR-loop-3).

use axum::extract::{Path, State};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

use super::{map, not_found};
use crate::error::ApiError;
use crate::state::AppState;

pub(super) fn routes() -> Router<AppState> {
    Router::new().route("/threads/{id}/steps/{seq}/prompt", get(prompt))
}

/// The prompt of the model step that asked for the tool call at `seq`,
/// read back only when asked and with secrets hidden (NFR-loop-6).
async fn prompt(
    State(state): State<AppState>,
    Path((id, seq)): Path<(i64, u64)>,
) -> Result<Json<Value>, ApiError> {
    let calls = state
        .db()
        .thread_events_of_kind(id, "tool.call", seq, seq)
        .await?;
    let call = calls.first().ok_or_else(not_found)?;
    let (Some(turn), Some(step)) = (call.data.turn_id, call.data.step) else {
        return Err(not_found());
    };
    let step = u32::try_from(step).map_err(|_| not_found())?;
    let mut messages = state
        .agent()
        .step_prompt(id, turn, step)
        .await
        .map_err(map)?;
    // a prompt is kept a week: after that the page says it expired, like a blob that is gone
    if messages.is_empty() {
        messages.push(json!({ "role": "system", "parts": [{ "type": "expired" }] }));
    }
    // Never send a prompt that could not be checked for secrets.
    let redactor = state.vault().redactor(state.db()).await?;
    let messages = redactor.redact_json(&Value::Array(messages));
    Ok(Json(json!({ "step": step, "messages": messages })))
}
