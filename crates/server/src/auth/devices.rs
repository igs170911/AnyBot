//! Logout and the device list.

use anybot_store::Device;
use axum::Extension;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde_json::json;

use super::session::{self, log};
use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/logout", post(logout))
        .route("/devices", get(list))
        .route("/devices/revoke-all", post(revoke_all))
        .route("/devices/{id}", delete(revoke))
}

fn clearing(body: serde_json::Value) -> Result<Response, ApiError> {
    let value =
        HeaderValue::from_str(&session::clear_cookie()).map_err(|_| ApiError::internal())?;
    let mut res = (StatusCode::OK, Json(body)).into_response();
    res.headers_mut().append(header::SET_COOKIE, value);
    Ok(res)
}

async fn logout(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
) -> Result<Response, ApiError> {
    state.revoke_device(&device.id).await?;
    log(&state, "auth.logout", json!({ "device_id": device.id })).await?;
    clearing(json!({ "ok": true }))
}

async fn list(
    State(state): State<AppState>,
    Extension(me): Extension<Device>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let ips = state.db().device_ips().await?;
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
                "ip": ips.get(&d.id).cloned().unwrap_or_default(),
                "created_ms": d.created_ms,
                "last_seen_ms": d.last_seen_ms,
                "current": d.id == me.id,
            })
        })
        .collect();
    Ok(Json(json!({ "devices": devices })))
}

/// 全部登出 (FR-mach-17): every device, this one too; each signs in again.
async fn revoke_all(
    State(state): State<AppState>,
    Extension(me): Extension<Device>,
) -> Result<Response, ApiError> {
    for d in state.db().list_devices().await? {
        state.revoke_device(&d.id).await?;
        log(
            &state,
            "device.revoked",
            json!({ "device_id": d.id, "by": me.id }),
        )
        .await?;
    }
    clearing(json!({ "ok": true }))
}

async fn revoke(
    State(state): State<AppState>,
    Extension(me): Extension<Device>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    if !state.revoke_device(&id).await? {
        return Err(ApiError::missing("not_found_device"));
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

#[cfg(test)]
#[path = "devices_tests.rs"]
mod tests;
