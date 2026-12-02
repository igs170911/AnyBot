//! `/api/bots/{id}/thread` and `/api/threads/{id}/...`: chat messages, stop, queue.

mod manage;
#[cfg(test)]
mod tests;

use anybot_agent::{SendMode, SendOutcome, ThreadState};
use anybot_store::Thread;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

/// Longest message accepted, in characters.
const MAX_TEXT: usize = 20_000;
/// Longest `client_id` accepted.
const MAX_CLIENT_ID: usize = 100;
/// Messages per page when the client does not say.
const DEFAULT_LIMIT: u32 = 50;
/// Most messages per page.
const MAX_LIMIT: u32 = 200;

pub fn routes() -> Router<AppState> {
    Router::new()
        .merge(manage::routes())
        .route("/bots/{id}/thread", get(open))
        .route("/threads/{id}/messages", get(messages).post(send))
        .route("/threads/{id}/stop", post(stop))
        .route("/threads/{id}/regenerate", post(regenerate))
        .route("/threads/{id}/resend", post(resend))
        .route("/threads/{id}/queue/{seq}/cancel", post(cancel))
        .route("/threads/{id}/queue/{seq}/now", post(promote))
}

pub(super) fn not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "找不到這個對話")
}

pub(super) fn map(e: anybot_agent::Error) -> ApiError {
    match e {
        anybot_agent::Error::NotFound => not_found(),
        anybot_agent::Error::Busy => ApiError::conflict("對話進行中，不能這樣做"),
        anybot_agent::Error::Invalid(m) => ApiError::bad_request(m),
        anybot_agent::Error::Store(e) => e.into(),
    }
}

pub(super) fn thread_view(t: &Thread, state: ThreadState) -> Value {
    json!({
        "id": t.id,
        "bot_id": t.bot_id,
        "title": t.title(),
        "title_custom": t.title_custom,
        "state": state,
        "running": state == ThreadState::Running,
        "archived": t.archived_ms.is_some(),
        "updated_ms": t.updated_ms,
        "forked_from": t.forked_from.map(|f| json!({"thread_id": f.thread_id, "seq": f.seq})),
    })
}

/// The Bot's thread, made if it does not exist yet.
async fn open(
    State(state): State<AppState>,
    Path(bot_id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let live = state
        .db()
        .get_bot(bot_id)
        .await?
        .is_some_and(|b| b.deleted_ms.is_none());
    if !live {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "找不到這個 Bot"));
    }
    let t = state
        .agent()
        .open_thread(bot_id)
        .await
        .map_err(map)?
        .ok_or_else(not_found)?;
    Ok(Json(thread_view(&t, state.agent().state_of(t.id))))
}

#[derive(Deserialize)]
struct PageQuery {
    before: Option<u64>,
    limit: Option<u32>,
}

/// A page of the thread: the newest `limit` messages (a message of the
/// person or an answer) before `before`, oldest first.
async fn messages(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(q): Query<PageQuery>,
) -> Result<Json<Value>, ApiError> {
    let limit = q.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let page = state
        .agent()
        .messages(id, q.before, limit)
        .await
        .map_err(map)?;
    Ok(Json(
        serde_json::to_value(page).map_err(|_| ApiError::internal())?,
    ))
}

#[derive(Deserialize)]
struct SendBody {
    client_id: String,
    text: String,
    #[serde(default)]
    mode: Mode,
}

#[derive(Deserialize, Default, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Mode {
    #[default]
    Queue,
    Now,
}

fn outcome_view(o: SendOutcome) -> Value {
    json!({ "seq": o.seq, "queued": o.queued, "duplicate": o.duplicate })
}

async fn send(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<SendBody>,
) -> Result<Json<Value>, ApiError> {
    let id_len = body.client_id.chars().count();
    if id_len == 0 || id_len > MAX_CLIENT_ID {
        return Err(ApiError::bad_request("client_id 不能是空的"));
    }
    if body.text.trim().is_empty() || body.text.chars().count() > MAX_TEXT {
        return Err(ApiError::bad_request("訊息不能空白，也不能太長"));
    }
    let mode = match body.mode {
        Mode::Queue => SendMode::Queue,
        Mode::Now => SendMode::Now,
    };
    let out = state
        .agent()
        .send(id, body.client_id, body.text, mode)
        .await
        .map_err(map)?;
    Ok(Json(outcome_view(out)))
}

async fn stop(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Json<Value>, ApiError> {
    state.agent().thread(id).await.map_err(map)?;
    Ok(Json(json!({ "stopped": state.agent().stop(id) })))
}

/// Write the last answer again; the old one stays as a version.
async fn regenerate(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    state.agent().regenerate(id).await.map_err(map)?;
    Ok(Json(json!({ "ok": true })))
}

/// Answer the last message again when it got no reply.
async fn resend(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    state.agent().resend(id).await.map_err(map)?;
    Ok(Json(json!({ "ok": true })))
}

async fn cancel(
    State(state): State<AppState>,
    Path((id, seq)): Path<(i64, u64)>,
) -> Result<Json<Value>, ApiError> {
    let done = state.agent().cancel_queued(id, seq).await.map_err(map)?;
    if !done {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "這則排隊的訊息已經不在了",
        ));
    }
    Ok(Json(json!({ "ok": true })))
}

async fn promote(
    State(state): State<AppState>,
    Path((id, seq)): Path<(i64, u64)>,
) -> Result<Json<Value>, ApiError> {
    let done = state.agent().promote_queued(id, seq).await.map_err(map)?;
    if !done {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "這則排隊的訊息已經不在了",
        ));
    }
    Ok(Json(json!({ "ok": true })))
}
