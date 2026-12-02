//! HTTP server: the JSON API and the web page embedded in the binary.

mod api;
mod auth;
mod error;
mod gateway;
mod listen;
mod state;
mod static_files;
mod tls;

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
    if let Err(e) = state.tls().refresh(state.db(), state.vault()).await {
        eprintln!("https 憑證準備失敗，先用 http：{e}");
    }
    tokio::spawn(daily_tls_upkeep(state.clone()));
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

/// Once a day: reissue the site certificate if it is about to expire or an
/// address of this machine is no longer covered.
async fn daily_tls_upkeep(state: AppState) {
    const DAY: std::time::Duration = std::time::Duration::from_secs(24 * 3600);
    loop {
        tokio::select! {
            () = tokio::time::sleep(DAY) => {}
            () = state.shutting_down() => return,
        }
        if let Err(e) = state.tls().refresh(state.db(), state.vault()).await {
            eprintln!("https 憑證更新失敗：{e}");
        }
    }
}
