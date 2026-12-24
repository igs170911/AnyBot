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
    set_taken(&state, thread, body.taken).await?;
    Ok(Json(json!({ "taken": body.taken })))
}

/// Put the tab of `thread` into the person's hands, or back into the Bot's.
async fn set_taken(state: &AppState, thread: i64, taken: bool) -> Result<(), ApiError> {
    let was = state.browser().is_taken(thread);
    if taken {
        state.browser().set_taken(thread, true);
    } else {
        let bot = state.db().get_thread(thread).await?.map_or(0, |t| t.bot_id);
        state.browser().let_go(bot, thread).await;
    }
    if was != taken {
        crate::api::live::taken(state, taken, thread, "browser", HOST_ID).await?;
    }
    Ok(())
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
            let shows = state.shows();
            let before = shows.before_browser(state, thread, &body).await;
            let done = state.browser().input(thread, &body).await;
            done.map_err(|_| ApiError::bad("browser_input"))?;
            if let Some(before) = before {
                shows.done(state, thread, &body, before).await;
            }
            Ok(())
        }
        None => Err(ApiError::missing("browser_not_open")),
    }
}

/// Keep the browser of `thread` in the person's hands until they give it back, also after the Bot's turn: with the
/// tab that is open, or a new one.
pub(in crate::api) async fn hold(state: &AppState, thread: i64) -> Result<(), ApiError> {
    let th = state.db().get_thread(thread).await?;
    let bot = th
        .ok_or_else(|| ApiError::missing("not_found_thread"))?
        .bot_id;
    let was = state.browser().is_taken(thread);
    if let Err(e) = state.browser().hold(bot, thread).await {
        eprintln!("anybot: no tab for the person to show a job in: {e}");
        return Err(ApiError::clash("show_no_browser"));
    }
    if !was {
        crate::api::live::taken(state, true, thread, "browser", HOST_ID).await?;
    }
    Ok(())
}
