//! The JSON API under `/api`: one module per resource, routes joined here.

mod attachments;
mod bots;
mod browser;
mod changes;
mod events;
mod face_presets;
mod files;
pub(crate) mod flow_hooks;
mod flow_runs;
mod flow_schedule;
pub(crate) mod flow_watch;
mod flows;
mod gate;
mod groups;
mod history;
mod https;
mod jobs;
mod live;
mod live_ws;
mod machine_update;
mod machines;
pub(crate) mod mcp;
mod memory;
mod memory_embed;
mod memory_map;
mod memory_probe;
pub(crate) mod needs;
mod now;
#[cfg(test)]
mod old_events_tests;
mod ops;
mod pages;
mod pictures;
mod projects;
mod providers;
mod push;
#[cfg(test)]
mod refusals_tests;
pub(crate) mod repo;
mod runtime;
mod schedule;
mod screen;
mod search;
mod secrets;
mod settings;
mod setup;
mod show;
mod skills;
mod storage;
mod tasks;
mod threads;
mod try_it;
mod update;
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
        .merge(mcp::routes())
        .merge(screen::routes())
        .merge(memory::routes())
        .merge(memory_probe::routes())
        .merge(memory_embed::routes())
        .merge(memory_map::routes())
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
        .merge(projects::routes())
        .merge(changes::routes())
        .merge(repo::routes())
        .merge(providers::routes())
        .merge(push::routes())
        .merge(setup::routes())
        .merge(storage::routes())
        .merge(runtime::routes())
        .merge(jobs::routes())
        .merge(update::routes())
        .merge(machine_update::routes())
        .merge(needs::routes())
        .merge(now::routes())
        .merge(ops::routes())
        .merge(pages::routes())
        .merge(pictures::routes())
        .merge(try_it::routes())
        .merge(threads::routes())
        .merge(search::routes())
        .merge(secrets::routes())
        .merge(show::routes())
        .merge(skills::routes())
        .layer(axum::middleware::from_fn_with_state(state, auth::guard))
        .layer(axum::middleware::from_fn(crate::gzip::json))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::json;

    use crate::test_support::Client;

    #[tokio::test]
    async fn every_resource_is_joined_under_api() {
        let mut c = Client::fresh("api-joined");
        c.post("/api/auth/setup", json!({"password": "longenough"}))
            .await;
        for path in ["/api/system/runtime", "/api/system/storage", "/api/devices"] {
            assert_eq!(c.get(path).await.status, StatusCode::OK, "{path}");
        }
        assert_eq!(
            c.get("/api/no-such-thing").await.status,
            StatusCode::NOT_FOUND
        );
    }
}
