//! `/api/machines/{id}/screen/…`: the person's hands on the screen of a machine (FR-scr-15):
//! 「我來操作」 pauses the Bots, 「交還給 Bot」 lets them go on.

use axum::extract::{Path, State};
use axum::routing::put;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/machines/{id}/screen/taken", put(take))
}

#[derive(Deserialize)]
struct Taken {
    taken: bool,
}

/// 「我來操作」 (`true`) makes every Bot that wants to act on this machine's screen wait; 「交還給 Bot」 (`false`) lets them go on.
async fn take(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<Taken>,
) -> Result<Json<Value>, ApiError> {
    if state.db().get_machine(id).await?.is_none() {
        return Err(ApiError::missing("not_found_machine"));
    }
    let was = state.screen_hold().is_taken(id);
    state.screen_hold().set_taken(id, body.taken);
    if was != body.taken {
        let kind = if body.taken {
            "screen.taken"
        } else {
            "screen.given_back"
        };
        let e = anybot_store::NewEvent::new(kind, "user", json!({ "machine": id }).to_string());
        state.db().append(e).await?;
    }
    Ok(Json(json!({ "taken": body.taken })))
}

#[cfg(test)]
mod tests;
