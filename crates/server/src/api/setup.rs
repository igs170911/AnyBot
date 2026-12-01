//! `/api/setup`: which first-run step is next, and the Ollama scan for step 2.

mod scan;
#[cfg(test)]
mod tests;

pub use scan::ScanConfig;

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/setup", get(step))
        .route("/setup/ollama-scan", post(ollama_scan))
}

/// Worked out from the data each time, never stored: no password is step 1,
/// no service step 2, no Bot step 3, and none of those is `null`.
async fn step(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let db = state.db();
    let step = if db.password_hash().await?.is_none() {
        Some(1)
    } else if db.list_providers().await?.is_empty() {
        Some(2)
    } else if db.list_bots(false).await?.is_empty() {
        Some(3)
    } else {
        None
    };
    Ok(Json(json!({ "step": step })))
}

/// The base URLs of the Ollama services found, this machine first.
async fn ollama_scan(State(state): State<AppState>) -> Json<Value> {
    let found = scan::scan(state.scan_config()).await;
    let urls: Vec<String> = found
        .iter()
        .map(|ip| format!("http://{ip}:{}/v1", state.scan_config().port))
        .collect();
    Json(json!({ "urls": urls }))
}
