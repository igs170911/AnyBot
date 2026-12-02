//! What the user does about a turn that paused or stopped, and the length of
//! the conversation: `/api/threads/{id}/resume`, `decide`, `summarize`, `context`.

use anybot_agent::Decision;
use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::map;
use crate::error::ApiError;
use crate::state::AppState;

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/threads/{id}/resume", post(resume))
        .route("/threads/{id}/decide", post(decide))
        .route("/threads/{id}/summarize", post(summarize))
        .route("/threads/{id}/context", get(context))
}

/// 「繼續」 on the card of an interrupted turn.
async fn resume(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    state.agent().resume(id).await.map_err(map)?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct DecideBody {
    /// `continue`, `stop`, `method` or `teach`.
    decision: String,
    /// Which method, for `method` (from 0).
    index: Option<usize>,
    /// What to teach, for `teach`.
    text: Option<String>,
}

/// The answer to the step-limit card or the stuck card.
async fn decide(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<DecideBody>,
) -> Result<Json<Value>, ApiError> {
    let decision = match body.decision.as_str() {
        "continue" => Decision::Continue,
        "stop" => Decision::Stop,
        "method" => Decision::Method(body.index.unwrap_or(0)),
        "teach" => {
            let text = body.text.unwrap_or_default();
            if text.trim().is_empty() {
                return Err(ApiError::bad_request("請寫下要教它的做法"));
            }
            Decision::Teach(text)
        }
        _ => return Err(ApiError::bad_request("不認得的選擇")),
    };
    state.agent().thread(id).await.map_err(map)?;
    if !state.agent().decide(id, decision) {
        return Err(ApiError::conflict("這張卡已經不用回答了"));
    }
    Ok(Json(json!({ "ok": true })))
}

/// 「整理對話」.
async fn summarize(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    state.agent().summarize_now(id).await.map_err(map)?;
    Ok(Json(json!({ "ok": true })))
}

/// The 「對話長度」 bar.
async fn context(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let info = state.agent().context_info(id).await.map_err(map)?;
    Ok(Json(json!(info)))
}
