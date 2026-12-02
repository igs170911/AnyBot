//! Copy, export and import of a Bot (the `.anybot` file).

use anybot_store::{Device, Error, PackUse};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde_json::Value;

use super::{detail, map_error, not_found};
use crate::error::ApiError;
use crate::state::AppState;

fn pack_error(e: Error) -> ApiError {
    match e {
        Error::BadRule(code) => ApiError::bad(&code),
        Error::NoSuchBot(_) => not_found(),
        other => map_error(other),
    }
}

/// `POST /api/bots/:id/copy`: same settings, models and rules; no conversations or memory.
pub(super) async fn copy(
    State(state): State<AppState>,
    axum::Extension(device): axum::Extension<Device>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let lang = crate::lang::of_device(&state, &device.id).await;
    let suffix = anybot_core::text(lang, "bot.copy_suffix").to_owned();
    let numbered = anybot_core::text(lang, "bot.name_numbered");
    let bot = state
        .db()
        .copy_bot(id, &suffix, numbered)
        .await
        .map_err(pack_error)?;
    detail(&state, &bot).await
}

/// `GET /api/bots/:id/export`: the file's content. Secrets, conversations and memory are not in it.
pub(super) async fn export(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let pack = state.db().export_bot(id, true).await.map_err(pack_error)?;
    Ok(Json(pack))
}

/// `POST /api/bots/import`: a new Bot from a file's content, with permissions tightened.
pub(super) async fn import(
    State(state): State<AppState>,
    axum::Extension(device): axum::Extension<Device>,
    Json(pack): Json<Value>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let lang = crate::lang::of_device(&state, &device.id).await;
    let how = PackUse {
        foreign: true,
        numbered: anybot_core::text(lang, "bot.name_numbered").to_owned(),
        ..PackUse::default()
    };
    let bot = state
        .db()
        .import_bot(&pack, how)
        .await
        .map_err(pack_error)?;
    Ok((StatusCode::OK, detail(&state, &bot).await?))
}
