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
    forced_type(path).map_or_else(|| file.metadata.mimetype().to_string(), str::to_string)
}

/// Types browsers require for the app manifest and the service worker.
fn forced_type(path: &str) -> Option<&'static str> {
    match path {
        "manifest.webmanifest" => Some("application/manifest+json"),
        "sw.js" => Some("text/javascript; charset=utf-8"),
        _ => None,
    }
}

/// The worker script and the page must always be revalidated, or an update
/// would never reach a device that already has the app; hashed assets never change.
fn cache_control(path: &str) -> &'static str {
    if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else if path.starts_with("fonts/") {
        // font slices keep their names; a week is long enough, and the worker keeps them anyway
        "public, max-age=604800"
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

    // These check the rules, not the built page: `web/dist` may be stale
    // right after a merge, and the e2e checks the real files are served.
    #[test]
    fn manifest_and_worker_get_the_types_browsers_require() {
        assert_eq!(
            super::forced_type("manifest.webmanifest"),
            Some("application/manifest+json")
        );
        assert!(super::forced_type("sw.js").is_some_and(|t| t.contains("javascript")));
        assert_eq!(super::forced_type("icon-512.png"), None);
    }

    #[test]
    fn worker_and_page_are_revalidated_hashed_assets_are_kept() {
        assert_eq!(super::cache_control("sw.js"), "no-cache");
        assert_eq!(super::cache_control("index.html"), "no-cache");
        assert!(super::cache_control("assets/index-abc.js").contains("immutable"));
        assert!(
            super::cache_control("fonts/gensen/gensen-400-01.woff2").contains("max-age=604800")
        );
    }

    #[tokio::test]
    async fn unknown_path_is_404() {
        let mut c = Client::fresh("static404");
        assert_eq!(c.get("/nope.js").await.status, StatusCode::NOT_FOUND);
    }
}
