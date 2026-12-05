//! `/api/threads/{id}/browser`: whether the Bot's tab is live and whether the person drives it, and the
//! person's mouse and keyboard going to it (FR-br-14).

use anybot_store::HOST_ID;
use axum::extract::{Path, State};
use axum::routing::put;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::live::browser_machine;
use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/threads/{id}/browser/taken", put(take))
}

#[derive(Deserialize)]
struct Taken {
    taken: bool,
}

/// 「我來操作」 (`true`) pauses the Bot's next browser step; 「交還給 Bot」 (`false`) lets it go on.
async fn take(
    State(state): State<AppState>,
    Path(thread): Path<i64>,
    Json(body): Json<Taken>,
) -> Result<Json<Value>, ApiError> {
    if body.taken && browser_machine(&state, thread).await.is_none() {
        return Err(ApiError::missing("browser_not_open"));
    }
    let was = state.browser().is_taken(thread);
    state.browser().set_taken(thread, body.taken);
    if was != body.taken {
        crate::api::live::taken(&state, body.taken, thread, "browser", HOST_ID).await?;
    }
    Ok(Json(json!({ "taken": body.taken })))
}

/// `apply_on` with the machine looked up now (the tests'; the live view keeps it for a while).
#[cfg(test)]
pub(super) async fn apply_input(
    state: &AppState,
    thread: i64,
    body: Value,
) -> Result<(), ApiError> {
    apply_on(state, thread, browser_machine(state, thread).await, body).await
}

/// What the person did in the live view of the Bot's tab (a move, a press, a click, a turn of the wheel, a key,
/// text), only while they drive it (FR-br-14). `machine` is where the tab is (`None`: no tab).
pub(super) async fn apply_on(
    state: &AppState,
    thread: i64,
    machine: Option<i64>,
    body: Value,
) -> Result<(), ApiError> {
    if !state.browser().is_taken(thread) {
        return Err(ApiError::clash("browser_not_taken"));
    }
    match machine {
        Some(hand) if hand != HOST_ID => state
            .hub()
            .live_input(hand, Some(thread), body)
            .await
            .map_err(|_| ApiError::clash("browser_not_open")),
        Some(_) => {
            if state.browser().live_page(thread).await.is_none() {
                return Err(ApiError::missing("browser_not_open"));
            }
            state
                .browser()
                .input(thread, &body)
                .await
                .map_err(|_| ApiError::bad("browser_input"))
        }
        None => Err(ApiError::missing("browser_not_open")),
    }
}
