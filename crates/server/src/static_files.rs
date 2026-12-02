//! Serving the web page that is embedded in the binary.

use axum::http::{StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "../../web/dist"]
struct WebAssets;

/// Router fallback: the embedded file for the path, or 404.
pub async fn static_file(uri: Uri) -> Response {
    let path = match uri.path().trim_start_matches('/') {
        "" => "index.html",
        p => p,
    };
    match WebAssets::get(path) {
        Some(file) => (
            [
                (header::CONTENT_TYPE, content_type(path, &file)),
                (header::CACHE_CONTROL, cache_control(path).to_string()),
            ],
            file.data,
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// The guessed type, except where browsers insist on a specific one.
fn content_type(path: &str, file: &rust_embed::EmbeddedFile) -> String {
    match path {
        "manifest.webmanifest" => "application/manifest+json".to_string(),
        "sw.js" => "text/javascript; charset=utf-8".to_string(),
        _ => file.metadata.mimetype().to_string(),
    }
}

/// The worker script and the page must always be revalidated, or an update
/// would never reach a device that already has the app; hashed assets never change.
fn cache_control(path: &str) -> &'static str {
    if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    }
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;

    use crate::test_support::Client;

    #[tokio::test]
    async fn index_html_is_served() {
        let mut c = Client::fresh("static");
        let r = c.get("/").await;
        assert_eq!(r.status, StatusCode::OK);
    }

    #[tokio::test]
    async fn manifest_has_its_own_type_and_icons_are_served() {
        let mut c = Client::fresh("staticmanifest");
        let r = c.get("/manifest.webmanifest").await;
        assert_eq!(r.status, StatusCode::OK);
        assert_eq!(r.headers["content-type"], "application/manifest+json");
        let r = c.get("/icon-512.png").await;
        assert_eq!(r.headers["content-type"], "image/png");
    }

    #[tokio::test]
    async fn worker_script_is_never_cached_and_assets_are() {
        let mut c = Client::fresh("staticsw");
        let r = c.get("/sw.js").await;
        assert_eq!(r.status, StatusCode::OK);
        assert_eq!(r.headers["cache-control"], "no-cache");
        assert!(
            r.headers["content-type"]
                .to_str()
                .unwrap()
                .contains("javascript")
        );
        assert!(r.text.contains("/index.html"), "the shell is in the list");
        let r = c.get("/").await;
        assert_eq!(r.headers["cache-control"], "no-cache");
    }

    #[tokio::test]
    async fn unknown_path_is_404() {
        let mut c = Client::fresh("static404");
        assert_eq!(c.get("/nope.js").await.status, StatusCode::NOT_FOUND);
    }
}
