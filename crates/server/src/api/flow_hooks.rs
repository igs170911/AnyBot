//! A workflow's webhook (wiki 18 FR-wf-4, NFR-wf-4): `POST /hooks/{id}` with
//! `Authorization: Bearer <password>` starts a run, and `/api/flows/{id}/hook`
//! shows the address and password, or makes a new password.
//!
//! The password is compared in constant time, the content is at most
//! [`HOOK_BYTES`] and goes to the first step as data, and wrong passwords
//! lock the caller's address like wrong logins do. Only the path is logged.

#[cfg(test)]
mod tests;

use std::net::SocketAddr;
use std::time::Instant;

use anybot_flows::{By, Graph, Kind, On};
use axum::body::Bytes;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Extension, Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::auth::password::random_hex;
use crate::error::ApiError;
use crate::state::AppState;
use crate::tls::Plain;

/// Most bytes a webhook call may send.
pub(crate) const HOOK_BYTES: usize = 64 * 1024;

/// `/api/flows/{id}/hook` (behind the login).
pub fn routes() -> Router<AppState> {
    Router::new().route("/flows/{id}/hook", get(show).post(renew))
}

/// `/hooks/{id}`: open to the network, the password is the key.
pub fn public_routes() -> Router<AppState> {
    Router::new()
        .route("/hooks/{id}", post(call))
        .layer(DefaultBodyLimit::max(HOOK_BYTES))
}

/// A new password: 16 random bytes as 32 hex characters (FR-wf-4 asks for 16 or more).
fn new_token() -> String {
    random_hex(16)
}

/// Whether two passwords are the same, in time that does not depend on where they differ.
fn same(a: &str, b: &str) -> bool {
    let (x, y) = (Sha256::digest(a.as_bytes()), Sha256::digest(b.as_bytes()));
    x.iter().zip(y.iter()).fold(0u8, |d, (p, q)| d | (p ^ q)) == 0
}

/// What the person copies: the address to call and the password.
fn view(state: &AppState, headers: &HeaderMap, plain: bool, id: i64, token: &str) -> Json<Value> {
    let (name, port) = crate::reach::reach(state, headers);
    let scheme = if plain { "http" } else { "https" };
    let host = crate::reach::host_port(&name, port);
    Json(json!({ "url": format!("{scheme}://{host}/hooks/{id}"), "token": token }))
}

async fn exists(state: &AppState, id: i64) -> Result<(), ApiError> {
    match state.db().get_flow(id).await? {
        Some(_) => Ok(()),
        None => Err(ApiError::missing("flow_not_found")),
    }
}

/// The address and password; the password is made the first time.
async fn show(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    plain: Option<Extension<Plain>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    exists(&state, id).await?;
    let token = state.db().ensure_flow_hook_token(id, &new_token()).await?;
    Ok(view(&state, &headers, plain.is_some(), id, &token))
}

/// 「換一組」: a new password; the old one stops working at once.
async fn renew(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    plain: Option<Extension<Plain>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    exists(&state, id).await?;
    let token = new_token();
    state.db().set_flow_hook_token(id, &token).await?;
    Ok(view(&state, &headers, plain.is_some(), id, &token))
}

/// The password the caller sent, if any.
fn bearer(headers: &HeaderMap) -> Option<&str> {
    let v = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = v.trim().split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then(|| token.trim())
}

/// Whether workflow `id` starts by webhook and `given` is its password.
async fn allowed(state: &AppState, id: &str, given: Option<&str>) -> Result<Option<i64>, ApiError> {
    let (Ok(id), Some(given)) = (id.parse::<i64>(), given) else {
        return Ok(None);
    };
    let Some(flow) = state.db().get_flow(id).await? else {
        return Ok(None);
    };
    let g: Graph = serde_json::from_str(&flow.graph).unwrap_or_default();
    let webhook = matches!(
        g.trigger().map(|t| &t.kind),
        Some(Kind::Trigger {
            on: On::Webhook,
            ..
        })
    );
    let Some(token) = state.db().flow_hook_token(id).await? else {
        return Ok(None);
    };
    Ok((webhook && same(given, &token)).then_some(id))
}

/// Someone called a webhook: a run starts or waits in line (FR-wf-15). A
/// wrong password, an unknown workflow and one that does not start by
/// webhook all answer 401 alike, so the numbers cannot be guessed.
async fn call(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ip = peer.ip();
    if let Some(left) = state.hook_lockout().remaining(ip, Instant::now()) {
        return Err(ApiError::locked(left));
    }
    let Some(flow) = allowed(&state, &id, bearer(&headers)).await? else {
        let left = state.hook_lockout().failed(ip, Instant::now());
        return Err(left.map_or_else(ApiError::unauthorized, ApiError::locked));
    };
    state.hook_lockout().succeeded(ip);
    let input = anybot_flows::hook_input(&String::from_utf8_lossy(&body));
    let run = state
        .flows()
        .run(flow, By::Webhook, &input)
        .await
        .map_err(super::flows::flow_error)?;
    Ok((StatusCode::ACCEPTED, Json(json!({ "run_id": run }))))
}
