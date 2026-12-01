//! HTTP server: the JSON API and the web page embedded in the binary.

mod api;
mod auth;
mod error;
mod gateway;
mod listen;
mod state;
mod static_files;

#[cfg(test)]
mod test_support;

use std::future::Future;

use axum::Router;

pub use api::ScanConfig;
pub use listen::{FALLBACK_PORTS, bind};
pub use state::AppState;

/// Build the router (usable in-process, without a real port).
pub fn router(state: AppState) -> Router {
    Router::new()
        .nest("/api", api::router(state.clone()))
        .fallback(static_files::static_file)
        .with_state(state)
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
