//! HTTP server: the JSON API and the web page embedded in the binary.

mod api;
mod auth;
mod error;
mod gateway;
mod lang;
mod listen;
mod logs;
mod push;
mod state;
mod static_files;
mod tls;

#[cfg(test)]
mod test_push;
#[cfg(test)]
mod test_support;

use std::future::Future;

use axum::Router;

pub use anybot_files::{WATCH_ARG, end_leftovers as end_leftover_commands, watch as command_watch};
pub use anybot_sandbox::{LAUNCH_ARG as SANDBOX_ARG, launch as sandbox_launch};
pub use api::ScanConfig;
pub use auth::{ResetError, reset_password};
pub use listen::{FALLBACK_PORTS, bind};
pub use logs::Logs;
pub use state::AppState;

/// Folder of the generated TypeScript, from the repository root.
pub const GENERATED_TS_DIR: &str = "web/src/lib/generated";

/// The web's generated type files, `(file name, content)`: the event
/// bodies from `anybot_core::EVENTS` and the chat API from `anybot_agent`.
pub fn generated_ts() -> [(&'static str, String); 2] {
    [
        ("events.ts", anybot_core::events_ts()),
        ("api.ts", anybot_agent::api_ts()),
    ]
}

/// Build the router (usable in-process, without a real port).
pub fn router(state: AppState) -> Router {
    Router::new()
        .nest("/api", api::router(state.clone()))
        .merge(tls::download_routes())
        .fallback(static_files::static_file)
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            tls::to_https,
        ))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            logs::trace_requests,
        ))
        .with_state(state)
}

/// Serve on `listener` until `shutdown` resolves, then finish open requests.
pub async fn serve(
    listener: tokio::net::TcpListener,
    state: AppState,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    let notify = state.clone();
    let listener = tls::Mux::new(listener, state.tls().clone())?;
    if let Err(e) = state.tls().refresh(state.db(), state.vault()).await {
        eprintln!("https certificate setup failed, using http: {e}");
    }
    // the built-in skills go in the library the first time (FR-skill-7)
    if let Err(e) = anybot_skills::seed(state.db()).await {
        eprintln!("adding the built-in skills failed: {e}");
    }
    tokio::spawn(daily_tls_upkeep(state.clone()));
    tokio::spawn(push::run(state.clone()));
    tokio::spawn(logs::trace_turns(state.clone()));
    tokio::spawn(hourly_file_cleanup(state.clone()));
    tokio::spawn(nightly_journal(state.clone()));
    axum::serve(
        listener,
        router(state)
            .layer(axum::middleware::from_fn(peer_info))
            .into_make_service_with_connect_info::<tls::Peer>(),
    )
    .with_graceful_shutdown(async move {
        shutdown.await;
        notify.begin_shutdown();
    })
    .await
}

/// Tell the handlers who is connected and whether the connection is plain http.
async fn peer_info(
    axum::extract::ConnectInfo(peer): axum::extract::ConnectInfo<tls::Peer>,
    mut req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    req.extensions_mut()
        .insert(axum::extract::ConnectInfo(peer.addr));
    if !peer.secure {
        req.extensions_mut().insert(tls::Plain);
    }
    next.run(req).await
}

/// Every hour: remove what was attached but never sent with a message
/// and is more than a day old (FR-out-13), and large content (whole tool
/// outputs and prompts) not used for 30 days (FR-act-6).
async fn hourly_file_cleanup(state: AppState) {
    const HOUR: std::time::Duration = std::time::Duration::from_secs(3600);
    loop {
        if let Err(e) = state.db().clean_orphan_attachments().await {
            eprintln!("cleaning unused attachments failed: {e}");
        }
        state.db().sweep_blobs().await;
        let db = state.db().clone();
        let _ = tokio::task::spawn_blocking(move || anybot_files::sweep_legacy_outputs(&db)).await;
        tokio::select! {
            () = tokio::time::sleep(HOUR) => {}
            () = state.shutting_down() => return,
        }
    }
}

/// The hour (this computer's own time) the journals are written: late evening (FR-mem-8).
const JOURNAL_HOUR: i64 = 23;

/// Every night: each Bot's journal of the day, from the events that are new (FR-mem-8).
/// Checked every hour; what was already written is never read again, so a night
/// the machine slept through is made up the next time.
async fn nightly_journal(state: AppState) {
    const HOUR: std::time::Duration = std::time::Duration::from_secs(3600);
    loop {
        tokio::select! {
            () = tokio::time::sleep(HOUR) => {}
            () = state.shutting_down() => return,
        }
        let now = anybot_memory::now_ms();
        if state.curation().local_hour(now) != JOURNAL_HOUR {
            continue;
        }
        let Ok(tail) = state.db().tail_seq().await else {
            continue;
        };
        if let Err(e) = state.curation().journal(tail).await {
            eprintln!("writing the journals failed: {e}");
        }
    }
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
            eprintln!("https certificate renewal failed: {e}");
        }
    }
}
