//! `/api/import`: old data from the old version (wiki 22): where it is, the preview, the import with its progress, the past imports and taking one back.

#[cfg(test)]
mod tests;

use std::path::PathBuf;

use anybot_store::Device;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::import;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/import", get(overview).post(start))
        .route("/import/preview", post(preview))
        .route("/import/{id}/undo", post(undo))
}

#[derive(Deserialize)]
struct Folder {
    path: String,
}

/// The folder the person named: a whole path only.
fn folder_of(body: &Folder) -> Result<PathBuf, ApiError> {
    let p = PathBuf::from(body.path.trim());
    if !p.is_absolute() {
        return Err(ApiError::bad("import_path_bad"));
    }
    Ok(p)
}

fn refused(code: &str) -> ApiError {
    match code {
        "import_busy" | "import_not_done" => ApiError::clash(code),
        "import_no_batch" => ApiError::missing(code),
        c if c.starts_with("import_") => ApiError::bad(c),
        _ => ApiError::internal(),
    }
}

/// Where the old folder probably is, how the running import does, and the past imports.
async fn overview(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let batches: Vec<Value> = state
        .db()
        .import_batches(10)
        .await?
        .into_iter()
        .map(|b| {
            json!({ "id": b.id, "source": b.source, "started_ms": b.started_ms,
                    "finished_ms": b.finished_ms, "state": b.state, "report": b.report })
        })
        .collect();
    Ok(Json(json!({
        "found": anybot_legacy::default_folder().map(|p| p.display().to_string()),
        "progress": state.imports().progress(),
        "batches": batches,
    })))
}

async fn preview(
    State(state): State<AppState>,
    Json(body): Json<Folder>,
) -> Result<Json<Value>, ApiError> {
    let folder = folder_of(&body)?;
    import::preview(&state, &folder)
        .await
        .map(Json)
        .map_err(|c| refused(&c))
}

async fn start(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    Json(body): Json<Folder>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let folder = folder_of(&body)?;
    let lang = crate::lang::of_device(&state, &device.id).await;
    import::start(&state, folder, lang)
        .await
        .map_err(|c| refused(&c))?;
    Ok((StatusCode::ACCEPTED, Json(json!({ "ok": true }))))
}

async fn undo(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Json<Value>, ApiError> {
    if import::busy(&state) {
        return Err(ApiError::clash("import_busy"));
    }
    let removed = import::undo(&state, id, "undone")
        .await
        .map_err(|c| refused(&c))?;
    Ok(Json(json!({ "removed": removed })))
}
