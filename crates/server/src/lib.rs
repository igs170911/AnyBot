//! HTTP server: the JSON API and the web page embedded in the binary.

mod auth;
mod devices;
mod error;
mod events;
mod guard;
mod listen;
mod lockout;
mod password;
mod providers;
mod session;
mod settings;
mod state;
mod try_it;

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;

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
    Router::new()
        .nest("/api", api_router(state.clone()))
        .fallback(static_file)
        .with_state(state)
}

/// Everything under `/api`.
fn api_router(state: AppState) -> Router<AppState> {
    Router::new()
        .merge(auth::routes())
        .merge(devices::routes())
        .merge(events::routes())
        .merge(settings::routes())
        .merge(providers::routes())
        .merge(try_it::routes())
        .layer(axum::middleware::from_fn_with_state(state, guard::guard))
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
    axum::serve(
        listener,
        router(state).into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        shutdown.await;
        notify.begin_shutdown();
    })
    .await
}
