//! `/api/skills` and `/api/bots/{id}/skills`: the skill library and what a Bot knows of it.

#[cfg(test)]
mod tests;

use axum::extract::{Path, State};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/bots/{id}/skills", get(of_bot))
}

/// The skills a Bot is offered, for the 「/」 menu of its chat (FR-chat-6).
async fn of_bot(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    if state.db().get_bot(id).await?.is_none() {
        return Err(ApiError::missing("not_found_bot"));
    }
    let list = anybot_skills::slash_entries(state.db(), id).await;
    let skills: Vec<Value> = list
        .iter()
        .map(
            |s| json!({ "id": s.id, "name": s.name, "description": s.description, "hint": s.hint }),
        )
        .collect();
    Ok(Json(json!({ "skills": skills })))
}
