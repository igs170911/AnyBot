//! `/api/auth/*`: set the password, log in, log out.

mod change;
mod devices;
mod guard;
mod lockout;
pub(crate) mod password;
mod reset;
pub(crate) mod session;

#[cfg(test)]
mod tests;

pub(crate) use guard::guard;
pub(crate) use lockout::Lockouts;
pub use reset::{ResetError, reset_password};

use std::time::Instant;

use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};

use crate::tls::Plain;
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::json;
use std::net::{IpAddr, SocketAddr};

use crate::error::ApiError;
use crate::state::AppState;
use password::{MIN_PASSWORD_CHARS, hash_password, verify_password};
use session::{current_device, log, start_session};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/state", get(auth_state))
        .route("/auth/setup", post(setup))
        .route("/auth/login", post(login))
        .route("/auth/password", post(change::change_password))
        .merge(devices::routes())
}

#[derive(Deserialize)]
struct SetupBody {
    password: String,
    #[serde(default)]
    device_name: String,
}

#[derive(Deserialize)]
struct LoginBody {
    password: String,
    #[serde(default)]
    device_name: String,
}

async fn auth_state(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    let password_set = state.db().password_hash().await?.is_some();
    let logged_in = current_device(&state, &headers, None).await?.is_some();
    Ok(Json(
        json!({ "password_set": password_set, "logged_in": logged_in }),
    ))
}

/// A JSON answer that also sets the session cookie.
fn with_cookie(cookie: &str, body: serde_json::Value) -> Result<Response, ApiError> {
    let value = HeaderValue::from_str(cookie).map_err(|_| ApiError::internal())?;
    let mut res = (StatusCode::OK, Json(body)).into_response();
    res.headers_mut().append(header::SET_COOKIE, value);
    Ok(res)
}

async fn hash_off_thread(password: String) -> Result<String, ApiError> {
    tokio::task::spawn_blocking(move || hash_password(&password))
        .await
        .ok()
        .flatten()
        .ok_or_else(ApiError::internal)
}

async fn setup(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    plain: Option<Extension<Plain>>,
    Json(body): Json<SetupBody>,
) -> Result<Response, ApiError> {
    if state.db().password_hash().await?.is_some() {
        return Err(ApiError::clash("password_set"));
    }
    if body.password.chars().count() < MIN_PASSWORD_CHARS {
        return Err(ApiError::bad("password_short").with(&[("n", &MIN_PASSWORD_CHARS.to_string())]));
    }
    let hash = hash_off_thread(body.password).await?;
    if !state.db().set_password_hash_if_unset(hash).await? {
        return Err(ApiError::clash("password_set"));
    }
    let (id, token) = start_session(&state, &headers, &body.device_name).await?;
    log(
        &state,
        "auth.setup",
        json!({ "device_id": id, "ip": peer.ip().to_string() }),
    )
    .await?;
    with_cookie(
        &session::set_cookie(&token, plain.is_none()),
        json!({ "device_id": id }),
    )
}

async fn login(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    plain: Option<Extension<Plain>>,
    Json(body): Json<LoginBody>,
) -> Result<Response, ApiError> {
    let ip = peer.ip();
    if let Some(secs) = locked_for(&state, ip) {
        return Err(ApiError::locked(secs));
    }
    let Some(phc) = state.db().password_hash().await? else {
        return Err(ApiError::clash("password_unset"));
    };
    let password = body.password;
    let ok = tokio::task::spawn_blocking(move || verify_password(&password, &phc))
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
    let (id, token) = start_session(&state, &headers, &body.device_name).await?;
    log(
        &state,
        "auth.login",
        json!({ "device_id": id, "name": body.device_name.trim(), "ip": ip.to_string() }),
    )
    .await?;
    with_cookie(
        &session::set_cookie(&token, plain.is_none()),
        json!({ "device_id": id }),
    )
}

fn locked_for(state: &AppState, ip: IpAddr) -> Option<u64> {
    state.lockout().remaining(ip, Instant::now())
}
