//! `GET /api/system/storage`: where the data lives and how much each part takes (FR-set-25).

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/system/storage", get(storage))
}

/// The parts of the data folder, each with the files and folders that belong to it.
const PARTS: [(&str, &[&str]); 5] = [
    ("database", &["anybot.db", "anybot.db-wal", "anybot.db-shm"]),
    ("files", &["files"]),
    ("outputs", &["tool-output"]),
    ("backups", &["backups"]),
    // edits keep the old text here for a while, then sweep it away
    ("temp", &["file-backups"]),
];

/// Bytes under `path` (a file, or a folder and everything in it); links are not followed.
pub(crate) fn size_of(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    entries.flatten().map(|e| size_of(&e.path())).sum()
}

/// Each part's size, then `other` (everything else, secrets and external agents included), then the total.
pub(crate) fn measure(dir: &Path) -> (Vec<(&'static str, u64)>, u64) {
    let mut parts: Vec<(&'static str, u64)> = PARTS
        .iter()
        .map(|(id, names)| (*id, names.iter().map(|n| size_of(&dir.join(n))).sum()))
        .collect();
    let total = size_of(dir);
    let known: u64 = parts.iter().map(|(_, b)| b).sum();
    parts.push(("other", total.saturating_sub(known)));
    (parts, total)
}

async fn storage(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let dir: PathBuf = state
        .db()
        .path()
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    let shown = dir.to_string_lossy().into_owned();
    let (parts, total) = tokio::task::spawn_blocking(move || measure(&dir))
        .await
        .map_err(|_| ApiError::internal())?;
    let parts: Vec<Value> = parts
        .into_iter()
        .map(|(id, bytes)| json!({ "id": id, "bytes": bytes }))
        .collect();
    Ok(Json(
        json!({ "path": shown, "total": total, "parts": parts }),
    ))
}
