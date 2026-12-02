//! `PUT /api/bots/:id/members`: who is in a group chat.

use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{map_error, not_found};
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Deserialize)]
pub(super) struct MembersBody {
    members: Vec<i64>,
}

pub(super) async fn set_members(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<MembersBody>,
) -> Result<Json<Value>, ApiError> {
    if !state
        .db()
        .set_group_members(id, body.members)
        .await
        .map_err(map_error)?
    {
        return Err(not_found());
    }
    let saved = state.db().group_members(id).await.map_err(map_error)?;
    Ok(Json(json!({ "members": saved })))
}
