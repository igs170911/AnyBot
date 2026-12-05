//! `POST /api/threads/{id}/browser/own-window`: 「在我的電腦上開這頁，我自己登入」 (#550). The Bot's page
//! opens in an ordinary browser window on this computer's desktop with the Bot's profile; the person
//! drives (「你在操作」) until they close it, then the Bot goes on by itself: its steps were waiting, and
//! the question card the person picked this on is answered with `answer`.

use anybot_agent::Decision;
use anybot_store::HOST_ID;
use axum::extract::{Path, State};
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::live::browser_machine;
use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/threads/{id}/browser/own-window", post(open))
}

#[derive(Deserialize)]
struct Body {
    /// The answer to the waiting question card once the window is closed, in the person's words.
    #[serde(default)]
    answer: Option<String>,
}

/// Whether the person can open `thread`'s page in their own window: the Bot's browser is on this
/// computer, and it has a desktop.
pub(crate) async fn can_open(state: &AppState, thread: i64) -> bool {
    browser_machine(state, thread).await == Some(HOST_ID) && state.browser().can_open_for_person()
}

async fn open(
    State(state): State<AppState>,
    Path(thread): Path<i64>,
    Json(body): Json<Body>,
) -> Result<Json<Value>, ApiError> {
    if !can_open(&state, thread).await {
        return Err(ApiError::clash("browser_no_desktop"));
    }
    let closed = state
        .browser()
        .open_for_person(thread)
        .await
        .map_err(|e| match e {
            anybot_browser::Error::NoTab => ApiError::missing("browser_not_open"),
            other => ApiError::clash("browser_own_window").with(&[("why", &other.to_string())]),
        })?;
    crate::api::live::taken(&state, true, thread, "browser", HOST_ID).await?;
    let answer = body
        .answer
        .map(|a| a.trim().to_owned())
        .filter(|a| !a.is_empty());
    tokio::spawn(async move {
        let _ = closed.await;
        given_back(&state, thread, answer).await;
    });
    Ok(Json(json!({ "ok": true })))
}

/// The person closed their window: closing it is the hand-back, so every open page hears it, and the
/// question it was opened from is answered for the person; the turn goes on. `false` when no card waited.
pub(super) async fn given_back(state: &AppState, thread: i64, answer: Option<String>) -> bool {
    let _ = crate::api::live::taken(state, false, thread, "browser", HOST_ID).await;
    answer.is_some_and(|a| state.agent().decide(thread, Decision::Answer(a)))
}
