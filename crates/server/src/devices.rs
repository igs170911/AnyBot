//! Logout and the device list.

use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde_json::json;

use crate::error::ApiError;
use crate::session::{self, log, require_device};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/logout", post(logout))
        .route("/devices", get(list))
        .route("/devices/{id}", delete(revoke))
}

fn clearing(body: serde_json::Value) -> Result<Response, ApiError> {
    let value =
        HeaderValue::from_str(&session::clear_cookie()).map_err(|_| ApiError::internal())?;
    let mut res = (StatusCode::OK, Json(body)).into_response();
    res.headers_mut().append(header::SET_COOKIE, value);
    Ok(res)
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let device = require_device(&state, &headers).await?;
    state.db().revoke_device(&device.id).await?;
    log(&state, "auth.logout", json!({ "device_id": device.id })).await?;
    clearing(json!({ "ok": true }))
}

async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    let me = require_device(&state, &headers).await?;
    let devices: Vec<_> = state
        .db()
        .list_devices()
        .await?
        .into_iter()
        .map(|d| {
            json!({
                "id": d.id,
                "name": d.name,
                "user_agent": d.user_agent,
                "created_ms": d.created_ms,
                "last_seen_ms": d.last_seen_ms,
                "current": d.id == me.id,
            })
        })
        .collect();
    Ok(Json(json!({ "devices": devices })))
}

async fn revoke(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let me = require_device(&state, &headers).await?;
    if !state.db().revoke_device(&id).await? {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "找不到這個裝置"));
    }
    log(
        &state,
        "device.revoked",
        json!({ "device_id": id, "by": me.id }),
    )
    .await?;
    if id == me.id {
        return clearing(json!({ "ok": true }));
    }
    Ok(Json(json!({ "ok": true })).into_response())
}
