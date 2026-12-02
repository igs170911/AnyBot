//! `PUT /api/bots/:id`: change a Bot's name, text, face, pin or section.

use anybot_core::Face;
use anybot_store::{Bot, NewBot};
use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::Value;

use super::{checked_name, detail, map_error, not_found};
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Deserialize)]
pub(super) struct UpdateBody {
    name: Option<String>,
    description: Option<String>,
    instructions: Option<String>,
    face: Option<Value>,
    pinned: Option<bool>,
    sort: Option<i64>,
    /// Absent keeps the section, `null` takes the Bot out of it.
    #[serde(default, deserialize_with = "present")]
    group_id: Option<Option<i64>>,
}

fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<i64>>, D::Error> {
    Option::<i64>::deserialize(d).map(Some)
}

/// Fields not in the body keep their stored value.
fn merged(old: &Bot, b: UpdateBody) -> Result<NewBot, ApiError> {
    let face = match b.face {
        Some(v) => Face::from_json(&v).map_err(|e| ApiError::face(&e))?,
        None => old.face.clone(),
    };
    let description = b.description.unwrap_or_else(|| old.description.clone());
    let instructions = b.instructions.unwrap_or_else(|| old.instructions.clone());
    if description.chars().count() > 200 {
        return Err(ApiError::bad("desc_long"));
    }
    if instructions.chars().count() > 20_000 {
        return Err(ApiError::bad("instructions_long"));
    }
    Ok(NewBot {
        name: match b.name {
            Some(n) => checked_name(&n)?,
            None => old.name.clone(),
        },
        description,
        instructions,
        face,
        pinned: b.pinned.unwrap_or(old.pinned),
        sort: Some(b.sort.unwrap_or(old.sort)),
        group_id: b.group_id.unwrap_or(old.group_id),
    })
}

pub(super) async fn update(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<UpdateBody>,
) -> Result<Json<Value>, ApiError> {
    let old = state
        .db()
        .get_bot(id)
        .await
        .map_err(map_error)?
        .ok_or_else(not_found)?;
    let fields = merged(&old, body)?;
    let bot = state
        .db()
        .update_bot(id, fields)
        .await
        .map_err(map_error)?
        .ok_or_else(not_found)?;
    detail(&state, &bot).await
}
