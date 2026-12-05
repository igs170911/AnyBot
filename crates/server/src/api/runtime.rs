//! `/api/system/runtime`, `/api/system/restart` and `/api/system/db-check`:
//! this run of AnyBot, starting it again, and the database checking itself
//! (FR-set-18, 28).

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
        .route("/system/restart", post(restart))
        .route("/system/db-check", post(db_check))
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

/// The server finishes what it is answering, stops, and the program starts
/// itself again with the same folder (reading the port and address anew).
async fn restart(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    log(&state, "system.restart", json!({})).await?;
    state.run().request_restart();
    Ok(Json(json!({ "ok": true })))
}

/// SQLite's integrity check: `problems` is empty when the database is sound.
async fn db_check(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let problems = state.db().integrity_check().await?;
    Ok(Json(
        json!({ "ok": problems.is_empty(), "problems": problems }),
    ))
}
