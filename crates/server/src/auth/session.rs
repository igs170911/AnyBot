//! Device sessions: the cookie, and turning it back into a device.

use std::net::IpAddr;

use anybot_store::{Device, NewEvent};
use axum::http::{HeaderMap, header};

use super::password::{hash_token, random_hex};
use crate::error::ApiError;
use crate::state::AppState;

/// Name of the session cookie.
pub const COOKIE: &str = "anybot_session";

/// Ten years, in seconds.
const MAX_AGE: u64 = 315_360_000;

/// The token in the request's `Cookie` header.
pub fn token_from_headers(headers: &HeaderMap) -> Option<String> {
    let prefix = format!("{COOKIE}=");
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|part| part.trim().strip_prefix(prefix.as_str()))
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
}

/// `Set-Cookie` value that stores the token. Over https it is marked `Secure`, so an
/// old `http://` link never carries it in the clear.
pub fn set_cookie(token: &str, secure: bool) -> String {
    let secure = if secure { "; Secure" } else { "" };
    format!("{COOKIE}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={MAX_AGE}{secure}")
}

/// `Set-Cookie` value that removes the cookie.
pub fn clear_cookie() -> String {
    format!("{COOKIE}=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0")
}

/// The device behind the request's cookie, if it is valid and not revoked.
pub async fn current_device(
    state: &AppState,
    headers: &HeaderMap,
    ip: Option<IpAddr>,
) -> Result<Option<Device>, ApiError> {
    let Some(token) = token_from_headers(headers) else {
        return Ok(None);
    };
    Ok(state.db().device_by_token(&hash_token(&token), ip).await?)
}

/// Whether someone gave the device a name (none was given at the sign-in page).
pub fn is_named(device: &Device) -> bool {
    [anybot_core::Lang::ZhTw, anybot_core::Lang::En]
        .iter()
        .all(|l| device.name != anybot_core::text(*l, "default.device_name"))
}

/// Register a new device; returns its id and the secret token for the cookie.
pub async fn start_session(
    state: &AppState,
    headers: &HeaderMap,
    device_name: &str,
) -> Result<(String, String), ApiError> {
    let id = random_hex(8);
    let token = random_hex(32);
    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_owned();
    let mut name = device_name.trim().to_owned();
    if name.is_empty() {
        name = anybot_core::text(anybot_core::Lang::ZhTw, "default.device_name").to_owned();
    }
    state
        .db()
        .create_device(id.clone(), name.clone(), user_agent, hash_token(&token))
        .await?;
    Ok((id, token))
}

/// Append an auth-related event whose body is built from JSON.
pub async fn log(state: &AppState, kind: &str, body: serde_json::Value) -> Result<(), ApiError> {
    state
        .db()
        .append(NewEvent::new(kind, "you", body.to_string()))
        .await?;
    Ok(())
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
