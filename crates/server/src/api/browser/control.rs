//! `/api/threads/{id}/browser`: whether the Bot's tab is live and whether the person drives it, and the
//! person's mouse and keyboard going to it (FR-br-14).

use anybot_store::HOST_ID;
use axum::extract::{Path, State};
use axum::routing::{post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::live::browser_machine;
use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/threads/{id}/browser/taken", put(take))
        .route("/threads/{id}/browser/input", post(input))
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

async fn input(
    State(state): State<AppState>,
    Path(thread): Path<i64>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    if !state.browser().is_taken(thread) {
        return Err(ApiError::clash("browser_not_taken"));
    }
    match browser_machine(&state, thread).await {
        Some(hand) if hand != HOST_ID => state
            .hub()
            .live_input(hand, Some(thread), body)
            .await
            .map_err(|_| ApiError::clash("browser_not_open"))?,
        Some(_) => {
            let page = state.browser().live_page(thread).await;
            let page = page.ok_or_else(|| ApiError::missing("browser_not_open"))?;
            anybot_browser::send_input(&page, &body)
                .await
                .map_err(|_| ApiError::bad("browser_input"))?;
        }
        None => return Err(ApiError::missing("browser_not_open")),
    }
    Ok(Json(json!({ "ok": true })))
}
