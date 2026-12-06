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

/// A name for this computer itself (`127.0.0.1`, `localhost`, `[::1]`, with or without a port).
pub(crate) fn is_loopback_name(host: &str) -> bool {
    let name = if let Some(rest) = host.strip_prefix('[') {
        rest.split(']').next().unwrap_or_default()
    } else {
        host.rsplit_once(':').map_or(host, |(n, _)| n)
    };
    name.eq_ignore_ascii_case("localhost")
        || name
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

/// Middleware: answer 308 to `https://<same host><path>` for plain requests
/// while https is on, except for the root downloads and for this computer opening itself
/// (`http://127.0.0.1` from 127.0.0.1: browsers already treat it as secure, and the desktop app
/// on the same computer then never has a certificate to trust).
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
    let from_here = req
        .extensions()
        .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
        .is_some_and(|c| c.0.ip().is_loopback());
    if from_here && is_loopback_name(host) {
        return next.run(req).await;
    }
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

#[cfg(test)]
mod tests {
    use super::is_loopback_name;

    // FR-set-19
    #[test]
    fn only_names_of_this_computer_are_loopback() {
        for here in [
            "127.0.0.1",
            "127.0.0.1:7700",
            "localhost:7700",
            "LOCALHOST",
            "[::1]:7700",
        ] {
            assert!(is_loopback_name(here), "{here}");
        }
        for there in [
            "10.0.0.25:7700",
            "anybot.local",
            "[fe80::1]:7700",
            "localhost.example",
        ] {
            assert!(!is_loopback_name(there), "{there}");
        }
    }
}
