//! The JSON API under `/api`: one module per resource, routes joined here.

mod attachments;
mod bots;
mod browser;
mod events;
mod face_presets;
mod files;
pub(crate) mod flow_hooks;
mod flow_runs;
mod flow_schedule;
mod flows;
mod gate;
mod groups;
mod history;
mod https;
mod live;
mod live_ws;
mod machines;
mod memory;
mod providers;
mod push;
mod schedule;
mod screen;
mod search;
mod secrets;
mod settings;
mod setup;
mod skills;
mod storage;
mod tasks;
mod threads;
mod try_it;
mod workdir;

use axum::Router;

pub(crate) use flow_schedule::timer as schedule_timer;
pub use providers::saved_client_of;
pub use setup::ScanConfig;

use crate::auth;
use crate::state::AppState;

/// Everything under `/api`.
pub fn router(state: AppState) -> Router<AppState> {
    Router::new()
        .merge(auth::routes())
        .merge(attachments::routes())
        .merge(bots::routes())
        .merge(browser::routes())
        .merge(events::routes())
        .merge(gate::routes())
        .merge(groups::routes())
        .merge(history::routes())
        .merge(live::routes())
        .merge(machines::routes())
        .merge(screen::routes())
        .merge(memory::routes())
        .merge(face_presets::routes())
        .merge(files::routes())
        .merge(flows::routes())
        .merge(flow_runs::routes())
        .merge(schedule::routes())
        .merge(flow_schedule::routes())
        .merge(tasks::routes())
        .merge(workdir::routes())
        .merge(https::routes())
        .merge(settings::routes())
        .merge(providers::routes())
        .merge(push::routes())
        .merge(setup::routes())
        .merge(storage::routes())
        .merge(try_it::routes())
        .merge(threads::routes())
        .merge(search::routes())
        .merge(secrets::routes())
        .merge(skills::routes())
        .layer(axum::middleware::from_fn_with_state(state, auth::guard))
}
