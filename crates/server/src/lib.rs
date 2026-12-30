//! HTTP server: the JSON API and the web page embedded in the binary.

mod api;
mod auth;
mod backup;
mod chores;
mod copies;
mod disk;
mod error;
mod flow_hands;
mod gateway;
mod gzip;
mod hand;
mod hand_service;
mod hand_tab;
mod lang;
mod listen;
mod logs;
mod manage;
mod mcp_vault;
mod memory_embed;
mod needs_here;
mod needs_start;
mod node_here;
mod page_tool;
mod push;
mod reach;
mod runtime;
mod screen_here;
mod screen_hold;
mod shows;
mod state;
mod static_files;
mod tls;
mod turn_ends;
mod update;
mod video;

#[cfg(test)]
mod test_push;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod upkeep_tests;

use std::future::Future;

use axum::Router;

pub use anybot_files::{WATCH_ARG, end_leftovers as end_leftover_commands, watch as command_watch};
pub use anybot_sandbox::{LAUNCH_ARG as SANDBOX_ARG, launch as sandbox_launch};
pub use anybot_update::VERSION_ARG as UPDATE_VERSION_ARG;
pub use api::ScanConfig;
pub use auth::{ResetError, reset_password};
pub use hand::{join, pair_service};
pub use listen::{FALLBACK_PORTS, bind};
pub use logs::Logs;
pub use node_here::install_node;
pub use runtime::Run;
pub use screen_here::fetch_driver as fetch_screen_driver;
pub use state::AppState;
pub use update::back_out as back_out_update;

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
    // the `anybot` tool calls the API of this very state
    state.manage().bind(state.clone());
    Router::new()
        .nest("/api", api::router(state.clone()))
        .merge(tls::download_routes())
        .merge(api::flow_hooks::public_routes())
        .merge(api::mcp::public_routes())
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
    // the host is a machine too, named after this computer (FR-mach-3)
    if let Err(e) = state.db().ensure_host_name(tls::hostname()).await {
        eprintln!("naming the host machine failed: {e}");
    }
    // what this computer lacks of the list of what AnyBot needs, checked at every start (FR-set-34)
    if let Some(line) = needs_here::startup_line(&needs_here::report().await) {
        eprintln!("{line}");
    }
    // runs a stop cut off are marked interrupted; the next in line starts (FR-wf-17)
    if let Err(e) = state.flows().boot().await {
        eprintln!("starting the workflows failed: {e}");
    }
    // scheduled workflows run when their time comes, once however late (FR-sch-4, 8)
    // and the daily backup on the same timer and job table (FR-set-22)
    let daily = std::sync::Arc::new(backup::Daily {
        db: state.db().clone(),
    });
    // and the daily update check (FR-set-26)
    let check = std::sync::Arc::new(update::DailyCheck {
        db: state.db().clone(),
    });
    api::schedule_timer(&state)
        .with_job(backup::JOB_KIND, daily)
        .with_job(update::JOB_KIND, check)
        .spawn();
    // how the last update went, now that this program is up (FR-set-26)
    update::after_start(state.db()).await;
    // the memory's vectors are made in the background once there are notes (FR-mem-10)
    memory_embed::apply_saved(&state).await;
    state.meaning_arc().start();
    tokio::spawn(machine_events(state.clone()));
    // a full disk stops the Bots, and writes are tried again until one works
    tokio::spawn(state.agent().clone().pause_while_disk_full());
    tokio::spawn(disk::retry_while_full(state.clone()));
    tokio::spawn(daily_tls_upkeep(state.clone()));
    tokio::spawn(push::run(state.clone()));
    tokio::spawn(logs::trace_turns(state.clone()));
    tokio::spawn(turn_ends::watch(state.clone()));
    tokio::spawn(hourly_file_cleanup(state.clone()));
    tokio::spawn(nightly_journal(state.clone()));
    tokio::spawn(recut_notes(state.clone()));
    state.agent().hold_cut_off_work();
    tokio::spawn(resume_cut_off_work(state.clone()));
    tokio::spawn(screen_here::warm_up(state.clone()));
    tokio::spawn(needs_start::bring(state.clone()));
    tokio::spawn(screen_here::restart_when_switched_on(state.clone()));
    tokio::spawn(close_desks_at_stop(state.clone()));
    axum::serve(
        listener,
        router(state)
            .layer(axum::middleware::from_fn(peer_info))
            .into_make_service_with_connect_info::<tls::Peer>(),
    )
    .with_graceful_shutdown(async move {
        // a stop signal, or 「重新啟動」 (the program then starts itself again)
        let restart = notify.run().restart_requested();
        tokio::select! {
            () = shutdown => {}
            () = restart => {}
        }
        notify.begin_shutdown();
    })
    .await
}

/// The Bots' desktops of their own end with AnyBot (a watchdog ends them too when it is killed).
async fn close_desks_at_stop(state: AppState) {
    state.shutting_down().await;
    if let Some(desks) = state.screen().desks() {
        desks.close_all().await;
    }
}

/// The work a restart cut off goes on by itself (#561), a moment after start so the hands can come back first.
async fn resume_cut_off_work(state: AppState) {
    tokio::select! {
        () = tokio::time::sleep(std::time::Duration::from_secs(3)) => {}
        () = state.shutting_down() => return,
    }
    let since = anybot_machine::now_ms() - anybot_agent::RESUME_WITHIN_MS;
    match state.agent().resume_interrupted(since).await {
        Ok(went) if !went.is_empty() => eprintln!("went on with cut-off work in threads {went:?}"),
        Ok(_) => {}
        Err(e) => eprintln!("going on with cut-off work failed: {e}"),
    }
    // from now on conversations come back by themselves when their time comes (INV-follow-1)
    let agent = state.agent().clone();
    tokio::select! {
        () = agent.follow_up() => {}
        () = state.shutting_down() => {}
    }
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

/// Skills deleted more than 30 days ago go for good, with their cache folders (FR-skill-22): the
/// store kept a purge for this, but nothing called it, so deleted skills stayed forever.
async fn purge_skills(state: &AppState) {
    match state.db().skills_purge(anybot_memory::now_ms()).await {
        Ok(ids) => {
            let data = anybot_tools::paths::data_dir(state.db());
            for id in &ids {
                anybot_skills::cache::remove(&data, *id);
            }
            if !ids.is_empty() {
                eprintln!("removed {} skills deleted more than 30 days ago", ids.len());
            }
        }
        Err(e) => eprintln!("removing old deleted skills failed: {e}"),
    }
}

/// Every hour: remove what was attached but never sent with a message
/// and is more than a day old (FR-out-13), and large content (whole tool
/// outputs and prompts) not used for 30 days (FR-act-6), and temporary
/// screenshots past `files.temp_keep_hours` (M4-13), and the event table's upkeep.
async fn hourly_file_cleanup(state: AppState) {
    const HOUR: std::time::Duration = std::time::Duration::from_secs(3600);
    loop {
        if let Err(e) = state.db().clean_orphan_attachments().await {
            eprintln!("cleaning unused attachments failed: {e}");
        }
        state.db().sweep_blobs().await;
        // what the event table only needed while it happened (pieces of streamed text, old
        // prompts, long results a summary covers): the table must not grow without end
        match state
            .db()
            .tidy_events(anybot_memory::now_ms(), anybot_store::DETAIL_CAP)
            .await
        {
            Ok(t) if t != anybot_store::Tidied::default() => eprintln!(
                "tidied the events: {} text pieces, {} prompts, {} results shortened, {} bodies and {} blobs compressed, {} deleted Bots removed{}",
                t.chunks,
                t.prompts,
                t.results,
                t.squeezed,
                t.blobs,
                t.bots,
                if t.packed { ", space given back" } else { "" }
            ),
            Ok(_) => {}
            Err(e) => eprintln!("tidying the events failed: {e}"),
        }
        let keep = anybot_store::temp_keep_duration(state.db().temp_keep_hours().await);
        if let Err(e) = state.db().sweep_temp_files(keep).await {
            eprintln!("cleaning old screenshots failed: {e}");
        }
        purge_skills(&state).await;
        api::repo::drop_left_copies(&state).await;
        let db = state.db().clone();
        let _ = tokio::task::spawn_blocking(move || anybot_files::sweep_legacy_outputs(&db)).await;
        tokio::select! {
            () = tokio::time::sleep(HOUR) => {}
            () = state.shutting_down() => return,
        }
    }
}

/// The hour (in the zone in use, FR-set-14) the journals are written: late evening (FR-mem-8).
const JOURNAL_HOUR: u32 = 23;

/// Notes an earlier version cut in the middle of a link are cut again (INV-mem-10).
async fn recut_notes(state: AppState) {
    match anybot_memory::notes::recut(state.db()).await {
        Ok(0) => {}
        Ok(n) => println!("memory: {n} notes cut into chunks again"),
        Err(e) => eprintln!("memory: notes could not be cut again: {e}"),
    }
}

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
        if anybot_tools::zone(state.db()).await.hour(now) != JOURNAL_HOUR {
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

/// Every machine that pairs, goes online or offline is written as an event, so every open page updates.
async fn machine_events(state: AppState) {
    let mut changes = state.hub().changes();
    loop {
        let id = tokio::select! {
            r = changes.recv() => match r {
                Ok(id) => id,
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => 0,
                Err(_) => return,
            },
            () = state.shutting_down() => return,
        };
        let body = serde_json::json!({ "id": id });
        let e = anybot_store::NewEvent::new("machine.changed", "system", body.to_string());
        let _ = state.db().append(e).await;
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
