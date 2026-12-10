//! `/api/system/runtime`, `/api/system/timezones`, `/api/system/restart`,
//! `/api/system/db-check` and `/api/system/disk`: this run of AnyBot, the time
//! zones to pick from, starting it again, the database checking itself and
//! whether the disk is full (FR-set-14, 18, 28).

#[cfg(test)]
mod tests;

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};

use crate::auth::session::log;
use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/system/runtime", get(runtime))
        .route("/system/timezones", get(timezones))
        .route("/system/restart", post(restart))
        .route("/system/db-check", post(db_check))
        .route("/system/disk", get(disk))
}

/// The version, how long it has run, and where it really listens (`null`
/// before the server has a socket, e.g. in tests).
async fn runtime(State(state): State<AppState>) -> Json<Value> {
    let run = state.run();
    let (bind, port) = run.listening().unzip();
    Json(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "uptime_secs": run.uptime_secs(),
        "bind": bind,
        "port": port,
    }))
}

/// This computer's own time zone and every one the setting takes (FR-set-14).
async fn timezones() -> Json<Value> {
    Json(json!({
        "host": anybot_tools::host_zone().name(),
        "names": anybot_core::Zone::names(),
    }))
}

/// The server finishes what it is answering, stops, and the program starts
/// itself again with the same folder (reading the port and address anew).
async fn restart(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    log(&state, "system.restart", json!({})).await?;
    state.run().request_restart();
    Ok(Json(json!({ "ok": true })))
}

/// Whether writes hit a full disk, so the Bots are paused (wiki 11); the page
/// shows a red bar until this turns `false` by itself.
async fn disk(State(state): State<AppState>) -> Json<Value> {
    Json(json!({ "full": state.db().disk_full() }))
}

/// SQLite's integrity check: `problems` is empty when the database is sound.
async fn db_check(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let problems = state.db().integrity_check().await?;
    Ok(Json(
        json!({ "ok": problems.is_empty(), "problems": problems }),
    ))
}
