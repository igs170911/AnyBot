//! With https on, plain-http visitors are sent to the same address over https.

use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::state::AppState;

/// Marks a request that arrived over plain http on the real socket.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Plain;

/// Paths a device must be able to fetch before it trusts the root.
pub(crate) fn is_root_download(path: &str) -> bool {
    matches!(
        path,
        "/anybot-root.cer" | "/anybot-root.pem" | "/anybot-root.mobileconfig"
    )
}

/// Middleware: answer 308 to `https://<same host><path>` for plain requests
/// while https is on, except for the root downloads.
pub(crate) async fn to_https(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let plain = req.extensions().get::<Plain>().is_some();
    if !plain || !state.tls().enabled() || is_root_download(req.uri().path()) {
        return next.run(req).await;
    }
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok());
    let Some(host) = host else {
        return next.run(req).await;
    };
    let target = req.uri().path_and_query().map_or("/", |p| p.as_str());
    let Ok(location) = HeaderValue::from_str(&format!("https://{host}{target}")) else {
        return next.run(req).await;
    };
    let mut res = StatusCode::PERMANENT_REDIRECT.into_response();
    res.headers_mut().insert(header::LOCATION, location);
    // Switching https off again must work: browsers may not remember this.
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}
