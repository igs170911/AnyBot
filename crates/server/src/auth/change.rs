//! `POST /api/auth/password` (FR-set-17): change the password from a device that
//! knows the old one; every other device signs in again.

use std::net::SocketAddr;
use std::time::Instant;

use anybot_store::Device;
use axum::extract::{ConnectInfo, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use serde::Deserialize;
use serde_json::{Value, json};

use super::password::{MIN_PASSWORD_CHARS, verify_password};
use super::session::log;
use super::{hash_off_thread, locked_for};
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Deserialize)]
pub(super) struct ChangeBody {
    old: String,
    new: String,
}

/// A wrong old password counts like a wrong login (NFR-set-6); this device stays signed in.
pub(super) async fn change_password(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Extension(me): Extension<Device>,
    Json(body): Json<ChangeBody>,
) -> Result<Json<Value>, ApiError> {
    let ip = peer.ip();
    if let Some(secs) = locked_for(&state, ip) {
        return Err(ApiError::locked(secs));
    }
    if body.new.chars().count() < MIN_PASSWORD_CHARS {
        return Err(ApiError::bad("password_short").with(&[("n", &MIN_PASSWORD_CHARS.to_string())]));
    }
    let Some(phc) = state.db().password_hash().await? else {
        return Err(ApiError::clash("password_unset"));
    };
    let old = body.old;
    let ok = tokio::task::spawn_blocking(move || verify_password(&old, &phc))
        .await
        .map_err(|_| ApiError::internal())?;
    if !ok {
        let left = state.lockout().failed(ip, Instant::now());
        return Err(match left {
            Some(secs) => ApiError::locked(secs),
            None => ApiError::coded(StatusCode::UNAUTHORIZED, "wrong_password"),
        });
    }
    state.lockout().succeeded(ip);
    let hash = hash_off_thread(body.new).await?;
    state.db().replace_password_hash(hash).await?;
    let mut out = 0;
    for d in state.db().list_devices().await? {
        if d.id != me.id && state.revoke_device(&d.id).await? {
            out += 1;
        }
    }
    log(
        &state,
        "auth.password_changed",
        json!({ "device_id": me.id, "devices_logged_out": out }),
    )
    .await?;
    Ok(Json(json!({ "devices_logged_out": out })))
}
