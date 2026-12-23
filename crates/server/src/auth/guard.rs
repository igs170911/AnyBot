//! Rules applied to every `/api` request: same-origin writes and login.

use std::net::SocketAddr;

use axum::extract::{ConnectInfo, OriginalUri, Request, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::Response;

use anybot_store::Device;

use super::session::current_device;
use crate::error::ApiError;
use crate::manage::BotCaller;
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
    // a socket is opened with a GET, and the cookie goes along from any page on this host
    let socket = req.headers().contains_key(header::UPGRADE);
    if (!safe || socket) && !same_origin(req.headers()) {
        return Err(ApiError::coded(StatusCode::FORBIDDEN, "origin_forbidden"));
    }
    let path = req
        .extensions()
        .get::<OriginalUri>()
        .map_or_else(|| req.uri().path(), |u| u.0.path())
        .to_owned();
    // a request the `anybot` tool made for a Bot: the Bot is the device
    if let Some(bot) = req.extensions().get::<BotCaller>() {
        let device = Device {
            id: format!("bot-{}", bot.bot_id),
            name: bot.name.clone(),
            user_agent: "anybot-tool".to_owned(),
            created_ms: 0,
            last_seen_ms: 0,
            last_ip: String::new(),
            revoked_ms: None,
        };
        req.extensions_mut().insert(device);
        return Ok(next.run(req).await);
    }
    if PUBLIC.contains(&path.as_str()) {
        return Ok(next.run(req).await);
    }
    let peer = req.extensions().get::<ConnectInfo<SocketAddr>>();
    let device = current_device(&state, req.headers(), peer.map(|p| p.0.ip()))
        .await?
        .ok_or_else(ApiError::unauthorized)?;
    req.extensions_mut().insert(device);
    Ok(next.run(req).await)
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    #[test]
    fn a_write_must_come_from_a_page_of_this_host() {
        let ask = |origin: Option<&'static str>, host: &'static str| {
            let mut h = HeaderMap::new();
            h.insert(header::HOST, HeaderValue::from_static(host));
            if let Some(o) = origin {
                h.insert(header::ORIGIN, HeaderValue::from_static(o));
            }
            same_origin(&h)
        };
        assert!(ask(None, "10.0.0.7:7700"), "not a browser");
        assert!(ask(Some("http://10.0.0.7:7700"), "10.0.0.7:7700"));
        assert!(ask(Some("https://AnyBot.local"), "anybot.local"));
        for other in ["http://10.0.0.7:7701", "http://evil.example", "null"] {
            assert!(!ask(Some(other), "10.0.0.7:7700"), "{other}");
        }
    }
}
