//! `/api/bots/{id}/thread` and `/api/threads/{id}/...`: chat messages, stop, queue.

mod btw;
mod control;
#[cfg(test)]
mod control_tests;
mod manage;
mod prompt;
mod result;
#[cfg(test)]
mod tests;

use anybot_agent::{SendMode, SendOpts, SendOutcome, ThreadState};
use anybot_store::{Device, Thread};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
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
        .merge(btw::routes())
        .merge(control::routes())
        .merge(manage::routes())
        .merge(prompt::routes())
        .merge(result::routes())
        .route("/bots/{id}/thread", get(open))
        .route("/threads/{id}/messages", get(messages).post(send))
        .route("/threads/{id}/draft", get(get_draft).put(put_draft))
        .route("/threads/{id}/viewed", post(viewed))
        .route("/threads/{id}/stop", post(stop))
        .route("/threads/{id}/regenerate", post(regenerate))
        .route("/threads/{id}/resend", post(resend))
        .route("/threads/{id}/queue/{seq}/cancel", post(cancel))
        .route("/threads/{id}/queue/{seq}/now", post(promote))
}

pub(super) fn not_found() -> ApiError {
    ApiError::missing("not_found_thread")
}

pub(super) fn map(e: anybot_agent::Error) -> ApiError {
    match e {
        anybot_agent::Error::NotFound => not_found(),
        anybot_agent::Error::Busy => ApiError::clash("thread_busy"),
        anybot_agent::Error::Invalid { code, params } => {
            let refs: Vec<(&str, &str)> = params
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            ApiError::bad(code).with(&refs)
        }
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
        "running": matches!(state, ThreadState::Running | ThreadState::Waiting),
        "archived": t.archived_ms.is_some(),
        "updated_ms": t.updated_ms,
        "project": t.project_dir,
        "forked_from": t.forked_from.map(|f| json!({"thread_id": f.thread_id, "seq": f.seq})),
    })
}

/// The Bot's thread, made if it does not exist yet.
async fn open(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    Path(bot_id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let live = state
        .db()
        .get_bot(bot_id)
        .await?
        .is_some_and(|b| b.deleted_ms.is_none());
    if !live {
        return Err(ApiError::missing("not_found_bot"));
    }
    let t = state
        .agent()
        .open_thread(bot_id, Some(&device.id))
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
    Extension(device): Extension<Device>,
    Path(id): Path<i64>,
    Query(q): Query<PageQuery>,
) -> Result<Json<Value>, ApiError> {
    let limit = q.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let mut page = state
        .agent()
        .messages(id, q.before, limit)
        .await
        .map_err(map)?;
    page.read_seq = state.agent().read_mark(&device.id, id).await.map_err(map)?;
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
    /// Ids of files stored with `POST /attachments`.
    #[serde(default)]
    attachments: Vec<String>,
    /// The workflow open on the canvas beside the chat (FR-wf-22).
    #[serde(default)]
    canvas: Option<i64>,
    /// Sent from live voice chat (keeps memory, omits tools and heavy visual markup).
    #[serde(default)]
    voice: bool,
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
        return Err(ApiError::bad("client_id_empty"));
    }
    if (body.text.trim().is_empty() && body.attachments.is_empty())
        || body.text.chars().count() > MAX_TEXT
    {
        return Err(ApiError::bad("message_bad"));
    }
    let mut files = Vec::new();
    let bot = state.agent().thread(id).await.map_err(map)?.bot_id;
    for fid in &body.attachments {
        let a = state.db().get_attachment(fid).await?;
        let a = a.ok_or_else(|| ApiError::bad("attachment_missing"))?;
        // 「attachment」 rules of the Bot's permission gate (FR-chat-9)
        super::attachments::check_gate(&state, bot, &a.name).await?;
        let mut shown = super::attachments::view(&a);
        // a copy in the Bot's work folder, where read_file finds it (FR-out-4)
        if let Some(src) = state.db().attachment_file(&a.id).await?
            && let Ok(at) =
                anybot_files::save_to_inbox(state.db(), (bot, Some(id)), &src, &a.name).await
        {
            shown["inbox"] = Value::String(at);
        }
        files.push(shown);
    }
    let mode = match body.mode {
        Mode::Queue => SendMode::Queue,
        Mode::Now => SendMode::Now,
    };
    // the model reads which workflow 「這個」 is; one that is gone is left out
    let canvas = match body.canvas {
        Some(f) => state
            .db()
            .get_flow(f)
            .await?
            .map(|f| json!({ "id": f.id, "name": f.name })),
        None => None,
    };
    let out = state
        .agent()
        .send_chat(
            id,
            body.client_id,
            body.text,
            mode,
            SendOpts {
                files,
                canvas,
                voice: body.voice,
            },
        )
        .await
        .map_err(map)?;
    Ok(Json(outcome_view(out)))
}

async fn get_draft(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    state.agent().thread(id).await.map_err(map)?;
    Ok(Json(json!({ "text": state.db().get_draft(id).await? })))
}

#[derive(Deserialize)]
struct DraftBody {
    text: String,
}

async fn put_draft(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<DraftBody>,
) -> Result<Json<Value>, ApiError> {
    if body.text.chars().count() > MAX_TEXT {
        return Err(ApiError::bad("draft_long"));
    }
    state.agent().thread(id).await.map_err(map)?;
    state.db().set_draft(id, &body.text).await?;
    Ok(Json(json!({ "ok": true })))
}

/// This device is looking at the thread: open it again next time.
async fn viewed(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    state.agent().thread(id).await.map_err(map)?;
    state.db().set_last_thread(&device.id, id).await?;
    Ok(Json(json!({ "ok": true })))
}

async fn stop(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Json<Value>, ApiError> {
    let (stopped, returned) = state.agent().stop_and_return(id).await.map_err(map)?;
    Ok(Json(json!({ "stopped": stopped, "returned": returned })))
}

/// `?fallback=1` on regenerate and resend: start with the Bot's first fallback model.
#[derive(Deserialize)]
struct RerunQuery {
    fallback: Option<bool>,
}

/// Write the last answer again; the old one stays as a version.
async fn regenerate(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(q): Query<RerunQuery>,
) -> Result<Json<Value>, ApiError> {
    if q.fallback == Some(true) {
        state.agent().rest_main_model(id).await.map_err(map)?;
    }
    state.agent().regenerate(id).await.map_err(map)?;
    Ok(Json(json!({ "ok": true })))
}

/// Answer the last message again when it got no reply.
async fn resend(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(q): Query<RerunQuery>,
) -> Result<Json<Value>, ApiError> {
    if q.fallback == Some(true) {
        state.agent().rest_main_model(id).await.map_err(map)?;
    }
    state.agent().resend(id).await.map_err(map)?;
    Ok(Json(json!({ "ok": true })))
}

async fn cancel(
    State(state): State<AppState>,
    Path((id, seq)): Path<(i64, u64)>,
) -> Result<Json<Value>, ApiError> {
    let done = state.agent().cancel_queued(id, seq).await.map_err(map)?;
    if !done {
        return Err(ApiError::missing("queued_gone"));
    }
    Ok(Json(json!({ "ok": true })))
}

async fn promote(
    State(state): State<AppState>,
    Path((id, seq)): Path<(i64, u64)>,
) -> Result<Json<Value>, ApiError> {
    let done = state.agent().promote_queued(id, seq).await.map_err(map)?;
    if !done {
        return Err(ApiError::missing("queued_gone"));
    }
    Ok(Json(json!({ "ok": true })))
}
