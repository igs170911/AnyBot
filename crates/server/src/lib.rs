//! HTTP server: the JSON API and the web page embedded in the binary.

mod listen;
mod state;

#[cfg(test)]
mod test_support;

use std::future::Future;

use axum::Router;
use axum::http::{StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use rust_embed::RustEmbed;

pub use listen::{FALLBACK_PORTS, bind};
pub use state::AppState;

#[derive(RustEmbed)]
#[folder = "../../web/dist"]
struct WebAssets;

/// Build the router (usable in-process, without a real port).
pub fn router(state: AppState) -> Router {
    Router::new().fallback(static_file).with_state(state)
}

async fn static_file(uri: Uri) -> Response {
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

/// Serve on `listener` until `shutdown` resolves, then finish open requests.
pub async fn serve(
    listener: tokio::net::TcpListener,
    state: AppState,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    let notify = state.clone();
    axum::serve(listener, router(state))
        .with_graceful_shutdown(async move {
            shutdown.await;
            notify.begin_shutdown();
        })
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    async fn get(path: &str) -> (StatusCode, String) {
        let db = crate::test_support::temp_db("static");
        let req = Request::builder().uri(path).body(Body::empty()).unwrap();
        let res = router(AppState::new(db)).oneshot(req).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (status, String::from_utf8_lossy(&bytes).into_owned())
    }

    #[tokio::test]
    async fn index_html_is_served() {
        let (status, body) = get("/").await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains("AnyBot"));
    }

    #[tokio::test]
    async fn unknown_path_is_404() {
        assert_eq!(get("/nope.js").await.0, StatusCode::NOT_FOUND);
    }
}
