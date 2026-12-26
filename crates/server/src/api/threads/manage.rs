//! A Bot's list of threads, and creating, renaming, archiving, deleting
//! (and taking that back), forking and marking them read.

#[cfg(test)]
mod tests;

use anybot_store::Device;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::super::projects::project_folder;
use super::{MAX_TEXT, map, not_found, thread_view};
use crate::error::ApiError;
use crate::state::AppState;

/// Threads per page when the client does not say.
const DEFAULT_LIMIT: u32 = 30;
/// Most threads per page.
const MAX_LIMIT: u32 = 100;

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/bots/{id}/threads", get(list).post(create))
        .route("/threads/{id}", get(show).put(update).delete(remove))
        .route("/threads/{id}/restore", post(undelete))
        .route("/threads/{id}/fork", post(fork))
        .route("/threads/{id}/read", post(read))
        .route("/threads/{id}/reactions", post(react))
}

async fn live_bot(state: &AppState, bot_id: i64) -> Result<(), ApiError> {
    let live = state
        .db()
        .get_bot(bot_id)
        .await?
        .is_some_and(|b| b.deleted_ms.is_none());
    if live {
        Ok(())
    } else {
        Err(ApiError::missing("not_found_bot"))
    }
}

#[derive(Deserialize)]
struct ListQuery {
    #[serde(default)]
    archived: bool,
    /// Only the threads of scheduled workflows (true), none of them (false),
    /// or both (absent) — wiki 17 FR-sch-5.
    scheduled: Option<bool>,
    before: Option<String>,
    limit: Option<u32>,
}

/// `"<updated_ms>.<id>"` of the last row of a page.
fn parse_cursor(s: &str) -> Option<(i64, i64)> {
    let (ms, id) = s.split_once('.')?;
    Some((ms.parse().ok()?, id.parse().ok()?))
}

async fn list(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    Path(bot_id): Path<i64>,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, ApiError> {
    live_bot(&state, bot_id).await?;
    let before = match q.before.as_deref() {
        Some(s) => Some(parse_cursor(s).ok_or_else(|| ApiError::bad("bad_cursor"))?),
        None => None,
    };
    let limit = q.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let rows = state
        .agent()
        .list_threads_in(bot_id, q.archived, q.scheduled, before, limit, &device.id)
        .await
        .map_err(map)?;
    let next = rows
        .last()
        .filter(|_| rows.len() == limit as usize)
        .map(|r| format!("{}.{}", r.thread.updated_ms, r.thread.id));
    let threads: Vec<Value> = rows
        .iter()
        .map(|r| {
            let mut v = thread_view(&r.thread, r.state);
            v["unread"] = json!(r.unread);
            v["failed"] = json!(r.failed);
            v
        })
        .collect();
    Ok(Json(json!({ "threads": threads, "next_before": next })))
}

#[derive(Default, Deserialize)]
struct CreateBody {
    /// The project folder it works in (「寫程式」); absent: the Bot's own work folder.
    project: Option<String>,
    /// In a copy of that project for this conversation alone (a git worktree).
    #[serde(default)]
    own: bool,
    /// Words to begin with later: it is 「還沒做」 until they are sent.
    draft: Option<String>,
}

async fn create(
    State(state): State<AppState>,
    Path(bot_id): Path<i64>,
    body: Option<Json<CreateBody>>,
) -> Result<Json<Value>, ApiError> {
    live_bot(&state, bot_id).await?;
    let body = body.map(|Json(b)| b).unwrap_or_default();
    if body
        .draft
        .as_ref()
        .is_some_and(|d| d.trim().is_empty() || d.chars().count() > MAX_TEXT)
    {
        return Err(ApiError::bad("message_bad"));
    }
    let dir = match body.project {
        Some(raw) => {
            let mut dir = project_folder(state.db(), &raw)?;
            if body.own {
                dir = super::super::repo::own_copy(&dir).await?;
            }
            Some(dir)
        }
        None => None,
    };
    let db = state.db();
    let made = match (body.draft, dir) {
        (Some(text), dir) => db.create_todo(bot_id, dir, text).await?,
        (None, Some(dir)) => db.create_project_thread(bot_id, dir).await?,
        (None, None) => db.create_thread(bot_id).await?,
    };
    let t = made.ok_or_else(|| ApiError::missing("not_found_bot"))?;
    Ok(Json(thread_view(&t, state.agent().state_of(t.id))))
}

#[derive(Deserialize)]
struct UpdateBody {
    title: Option<String>,
    archived: Option<bool>,
}

async fn show(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Json<Value>, ApiError> {
    let agent = state.agent();
    let t = agent.thread(id).await.map_err(map)?;
    Ok(Json(thread_view(&t, agent.state_of(id))))
}

async fn update(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<UpdateBody>,
) -> Result<Json<Value>, ApiError> {
    let agent = state.agent();
    let mut t = agent.thread(id).await.map_err(map)?;
    if let Some(title) = &body.title {
        t = agent.rename_thread(id, title).await.map_err(map)?;
    }
    if let Some(archived) = body.archived {
        t = agent.set_archived(id, archived).await.map_err(map)?;
    }
    Ok(Json(thread_view(&t, agent.state_of(id))))
}

async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    state.agent().delete_thread(id).await.map_err(map)?;
    Ok(Json(json!({ "ok": true })))
}

async fn undelete(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let agent = state.agent();
    let t = agent.undelete_thread(id).await.map_err(map)?;
    Ok(Json(thread_view(&t, agent.state_of(id))))
}

#[derive(Deserialize)]
struct SeqBody {
    seq: u64,
}

async fn fork(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<SeqBody>,
) -> Result<Json<Value>, ApiError> {
    let t = state
        .agent()
        .fork_thread(id, body.seq)
        .await
        .map_err(|_| not_found())?;
    Ok(Json(thread_view(&t, state.agent().state_of(t.id))))
}

async fn read(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    Path(id): Path<i64>,
    Json(body): Json<SeqBody>,
) -> Result<Json<Value>, ApiError> {
    state
        .agent()
        .mark_read(&device.id, id, body.seq)
        .await
        .map_err(map)?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct ReactBody {
    seq: u64,
    emoji: String,
    on: bool,
}

async fn react(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<ReactBody>,
) -> Result<Json<Value>, ApiError> {
    state
        .agent()
        .react(id, body.seq, &body.emoji, body.on)
        .await
        .map_err(map)?;
    Ok(Json(json!({ "ok": true })))
}
