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
            [(header::CONTENT_TYPE, file.metadata.mimetype().to_string())],
            file.data,
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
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
    async fn unknown_path_is_404() {
        let mut c = Client::fresh("static404");
        assert_eq!(c.get("/nope.js").await.status, StatusCode::NOT_FOUND);
    }
}
