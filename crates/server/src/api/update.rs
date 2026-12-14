//! `/api/system/update`: the update card (FR-set-26): what this version is,
//! whether a newer one is there, checking now, and installing it.

#[cfg(test)]
mod tests;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;
use crate::update::Refused;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/system/update", get(status))
        .route("/system/update/check", post(check))
        .route("/system/update/install", post(install))
}

/// An update error as the API answers it: its code, and the detail as a parameter.
pub(crate) fn update_error(e: &anybot_update::Error) -> ApiError {
    let status = match e {
        anybot_update::Error::NoSource => StatusCode::CONFLICT,
        anybot_update::Error::Download(_) => StatusCode::BAD_GATEWAY,
        _ => StatusCode::BAD_REQUEST,
    };
    ApiError::coded(status, e.code()).with(&[("detail", &e.detail())])
}

async fn status(State(state): State<AppState>) -> Json<Value> {
    Json(crate::update::status(state.db()).await)
}

/// Ask the update source now; the card then shows what it said.
async fn check(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    crate::update::check(state.db(), false)
        .await
        .map_err(|e| update_error(&e))?;
    Ok(Json(crate::update::status(state.db()).await))
}

/// Put the newer version in place and start again as it (the answer goes out first).
async fn install(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let (to, package) = crate::update::install(state.db(), state.run())
        .await
        .map_err(|r| match r {
            Refused::Busy => ApiError::clash("update_busy"),
            Refused::None => ApiError::clash("update_none"),
            Refused::Backup(e) => e.into(),
            Refused::Update(e) => update_error(&e),
        })?;
    if let Some(path) = package {
        return Ok(Json(
            json!({ "restarting": false, "to": to, "package": path }),
        ));
    }
    state.run().request_restart();
    Ok(Json(json!({ "restarting": true, "to": to })))
}
