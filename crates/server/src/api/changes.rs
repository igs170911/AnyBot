//! `/api/threads/{id}/changes` and `/rewind`: what a conversation changed in its project, and going
//! back to how the project was before a message.

#[cfg(test)]
mod tests;

use anybot_files::{Changes, KeepError, ReviewMark, Rewound, Since};
use anybot_store::NewEvent;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

/// Conversations looked at for one that works in the same project.
const THREADS: u32 = 300;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/threads/{id}/changes", get(changes))
        .route("/threads/{id}/review", get(review))
        .route("/threads/{id}/review/{seq}", delete(drop_mark))
        .route("/threads/{id}/rewind", post(rewind))
        .route("/threads/{id}/rewind/undo", post(undo))
        .route("/threads/{id}/rewind/{seq}", get(plan))
}

fn refused(e: &KeepError) -> ApiError {
    let status = match e {
        KeepError::Failed(_) => StatusCode::INTERNAL_SERVER_ERROR,
        _ => StatusCode::CONFLICT,
    };
    ApiError::coded(status, e.code()).with(&[("why", e.why())])
}

#[derive(Deserialize)]
struct Which {
    /// `turn`: only what the last turn changed.
    #[serde(default)]
    since: String,
}

async fn changes(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(q): Query<Which>,
) -> Result<Json<Changes>, ApiError> {
    let since = if q.since == "turn" {
        Since::LastTurn
    } else {
        Since::Start
    };
    let got = state.keeper().changes(id, since).await;
    got.map(Json).map_err(|e| refused(&e))
}

/// What the last `/review` marked on the changes.
async fn review(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<ReviewMark>>, ApiError> {
    let got = state.keeper().review(id).await;
    got.map(Json).map_err(|e| refused(&e))
}

/// The person is done with a mark.
async fn drop_mark(
    State(state): State<AppState>,
    Path((id, seq)): Path<(i64, u64)>,
) -> Result<StatusCode, ApiError> {
    let done = state.keeper().drop_mark(id, seq).await;
    done.map_err(|e| refused(&e))?;
    Ok(StatusCode::NO_CONTENT)
}

/// No Bot may be at work in the project while its files are put back or committed.
pub(super) async fn quiet(state: &AppState, id: i64) -> Result<(), ApiError> {
    let dir = state.db().thread_project(id).await?;
    for row in state.db().project_threads(THREADS, "").await? {
        let same = row.thread.id == id || row.thread.project_dir == dir;
        if same && state.agent().state_of(row.thread.id) != anybot_agent::ThreadState::Idle {
            return Err(ApiError::clash("project_busy"));
        }
    }
    Ok(())
}

fn shown(r: &Rewound) -> Json<Value> {
    Json(json!({ "files": r.files, "yours": r.yours, "event": r.event }))
}

/// What going back to before the message `seq` would do.
async fn plan(
    State(state): State<AppState>,
    Path((id, seq)): Path<(i64, u64)>,
) -> Result<Json<Value>, ApiError> {
    quiet(&state, id).await?;
    let none = std::collections::BTreeSet::new();
    let got = state.keeper().rewind(id, seq, &none, true).await;
    Ok(shown(&got.map_err(|e| refused(&e))?))
}

#[derive(Deserialize)]
struct Back {
    seq: u64,
    /// Files the person changed themself that are to go back too.
    #[serde(default)]
    also: std::collections::BTreeSet<String>,
}

async fn rewind(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(b): Json<Back>,
) -> Result<Json<Value>, ApiError> {
    quiet(&state, id).await?;
    let got = state.keeper().rewind(id, b.seq, &b.also, false).await;
    let done = got.map_err(|e| refused(&e))?;
    tell(&state, id, &done, "project_rewound").await?;
    Ok(shown(&done))
}

#[derive(Deserialize)]
struct Undo {
    event: u64,
}

async fn undo(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(b): Json<Undo>,
) -> Result<Json<Value>, ApiError> {
    quiet(&state, id).await?;
    let got = state.keeper().undo(id, b.event).await;
    let done = got.map_err(|e| refused(&e))?;
    tell(&state, id, &done, "project_rewind_undone").await?;
    Ok(shown(&done))
}

/// A line in the chat, so that later it is clear why the files are not as the answers say.
async fn tell(state: &AppState, id: i64, r: &Rewound, code: &str) -> Result<(), ApiError> {
    if r.event.is_none() {
        return Ok(());
    }
    let n = r.files.len().to_string();
    let body = json!({ "text": anybot_core::coded(code, &[("n", &n)]) });
    let mut e = NewEvent::new("chat.notice", "user", body.to_string());
    e.thread_id = Some(id);
    e.bot_id = state.db().get_thread(id).await?.map(|t| t.bot_id);
    state.db().append(e).await?;
    Ok(())
}
