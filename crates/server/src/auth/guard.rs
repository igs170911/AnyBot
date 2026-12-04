//! Rules applied to every `/api` request: same-origin writes and login.

use axum::extract::{OriginalUri, Request, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::Response;

use super::session::current_device;
use crate::error::ApiError;
use crate::state::AppState;

/// Paths that work without being logged in.
const PUBLIC: &[&str] = &[
    "/api/auth/state",
    "/api/auth/setup",
    "/api/auth/login",
    "/api/setup",
    // a hand proves itself with its own key in the first message
    "/api/machine/ws",
];

/// Whether `Origin` (if present) names the same host as `Host`. A missing
/// `Origin` passes: it means a client that is not a browser.
fn same_origin(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get(header::ORIGIN) else {
        return true;
    };
    let host = headers.get(header::HOST).and_then(|h| h.to_str().ok());
    let origin_host = origin.to_str().ok().and_then(|o| {
        o.strip_prefix("http://")
            .or_else(|| o.strip_prefix("https://"))
    });
    match (origin_host, host) {
        (Some(o), Some(h)) => o.eq_ignore_ascii_case(h),
        _ => false,
    }
}

/// Middleware: Origin check on writes, then the login check.
pub async fn guard(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let safe = matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    if !safe && !same_origin(req.headers()) {
        return Err(ApiError::coded(StatusCode::FORBIDDEN, "origin_forbidden"));
    }
    let path = req
        .extensions()
        .get::<OriginalUri>()
        .map_or_else(|| req.uri().path(), |u| u.0.path())
        .to_owned();
    if PUBLIC.contains(&path.as_str()) {
        return Ok(next.run(req).await);
    }
    let device = current_device(&state, req.headers())
        .await?
        .ok_or_else(ApiError::unauthorized)?;
    req.extensions_mut().insert(device);
    Ok(next.run(req).await)
}
