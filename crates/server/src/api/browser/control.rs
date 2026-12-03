//! `/api/threads/{id}/browser`: whether the Bot's tab is live and whether the person drives it, and the
//! person's mouse and keyboard going to it (FR-br-14).

use axum::extract::{Path, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/threads/{id}/browser", get(status))
        .route("/threads/{id}/browser/taken", put(take))
        .route("/threads/{id}/browser/input", post(input))
}

async fn status(State(state): State<AppState>, Path(thread): Path<i64>) -> Json<Value> {
    let live = state.browser().live_page(thread).await.is_some();
    Json(json!({ "live": live, "taken": state.browser().is_taken(thread) }))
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
    if body.taken && state.browser().live_page(thread).await.is_none() {
        return Err(ApiError::missing("browser_not_open"));
    }
    state.browser().set_taken(thread, body.taken);
    Ok(Json(json!({ "taken": body.taken })))
}

async fn input(
    State(state): State<AppState>,
    Path(thread): Path<i64>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    if !state.browser().is_taken(thread) {
        return Err(ApiError::clash("browser_not_taken"));
    }
    let Some(page) = state.browser().live_page(thread).await else {
        return Err(ApiError::missing("browser_not_open"));
    };
    anybot_browser::send_input(&page, &body)
        .await
        .map_err(|_| ApiError::bad("browser_input"))?;
    Ok(Json(json!({ "ok": true })))
}
