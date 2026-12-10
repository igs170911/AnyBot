//! `/api/system/jobs`: the background job table as 診斷 shows it (wiki 20
//! ARCH-8): each job, when it runs next and how it went last. Read only.

#[cfg(test)]
#[path = "jobs_tests.rs"]
mod tests;

use std::collections::HashMap;

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/system/jobs", get(jobs))
}

/// Every job: `kind`, a `name` (the workflow's, empty for the other kinds),
/// the next time, the last time it came round, the failures in a row and
/// whether it is paused.
async fn jobs(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let names: HashMap<i64, String> = state
        .db()
        .list_flows()
        .await?
        .into_iter()
        .map(|f| (f.id, f.name))
        .collect();
    let rows: Vec<Value> = state
        .db()
        .all_jobs()
        .await?
        .into_iter()
        .map(|j| {
            let name = if j.kind == anybot_flows::JOB_KIND {
                names.get(&j.ref_id).cloned().unwrap_or_default()
            } else {
                String::new()
            };
            json!({ "kind": j.kind, "ref_id": j.ref_id, "name": name,
                    "next_ms": j.next_ms, "last_ms": j.last_ms, "fails": j.fails,
                    "paused": j.paused_ms.is_some(), "paused_why": j.paused_why })
        })
        .collect();
    Ok(Json(json!({ "jobs": rows })))
}
