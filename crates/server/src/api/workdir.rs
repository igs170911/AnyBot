//! `/api/workdir`: browse a Bot's work folder, and open what is in it.

mod delete;
mod ops;
#[cfg(test)]
mod tests;

use std::path::{Path as FsPath, PathBuf};

use anybot_files::{is_private, resolve_path, work_dir};
use anybot_store::detect_file_kind;
use axum::extract::{Query, State};
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::files::{is_workbook, serve, table_answer};
use crate::error::ApiError;
use crate::state::AppState;

/// Biggest file shown or sent from here, in bytes.
const MAX_BYTES: u64 = 200 * 1024 * 1024;
/// Most entries of one folder listed.
const MAX_ENTRIES: usize = 5000;

pub fn routes() -> Router<AppState> {
    ops::add(delete::add(
        Router::new()
            .route("/workdir", get(list))
            .route("/workdir/file", get(file)),
    ))
}

#[derive(Deserialize)]
struct At {
    bot: i64,
    /// The conversation the path is from: one in a project has its files there.
    thread: Option<i64>,
    machine: Option<String>,
    #[serde(default)]
    path: String,
    download: Option<u8>,
    table: Option<u8>,
    sheet: Option<usize>,
}

/// The real folder and the real path asked for, which must be inside it.
async fn target(state: &AppState, at: &At) -> Result<(PathBuf, PathBuf), ApiError> {
    if at.machine.as_deref().is_some_and(|m| m != "host") {
        return Err(ApiError::coded(
            axum::http::StatusCode::CONFLICT,
            "workdir_offline",
        ));
    }
    if state.db().get_bot(at.bot).await?.is_none() {
        return Err(ApiError::missing("not_found_bot"));
    }
    // looking never makes the folder: one that is not there yet is empty
    let root = work_dir(state.db(), at.bot, at.thread)
        .await
        .map_err(|_| ApiError::internal())?;
    let root = root.canonicalize().unwrap_or(root);
    let path = resolve_path(
        state.db(),
        at.bot,
        &format!("{}/{}", root.display(), at.path),
    )
    .await
    .map_err(|_| ApiError::internal())?;
    if !path.starts_with(&root) || is_private(state.db(), &path) {
        return Err(ApiError::bad("workdir_outside"));
    }
    Ok((root, path))
}

fn entry(e: &std::fs::DirEntry) -> Option<Value> {
    let meta = e.metadata().ok()?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0));
    Some(json!({
        "name": e.file_name().to_string_lossy(),
        "dir": meta.is_dir(),
        "bytes": if meta.is_dir() { 0 } else { meta.len() },
        "mtime_ms": mtime,
    }))
}

async fn list(
    State(state): State<AppState>,
    Query(at): Query<At>,
) -> Result<Json<Value>, ApiError> {
    let (root, path) = target(&state, &at).await?;
    let db = state.db().clone();
    let is_root = at.path.is_empty();
    let entries = tokio::task::spawn_blocking(move || {
        let mut out: Vec<Value> = Vec::new();
        let Ok(dir) = std::fs::read_dir(&path) else {
            return is_root.then(Vec::new);
        };
        for e in dir.flatten().take(MAX_ENTRIES) {
            if !is_private(&db, &e.path())
                && let Some(v) = entry(&e)
            {
                out.push(v);
            }
        }
        // folders first, then by name
        out.sort_by(|a, b| {
            let key = |v: &Value| {
                (
                    v["dir"] != true,
                    v["name"].as_str().unwrap_or("").to_lowercase(),
                )
            };
            key(a).cmp(&key(b))
        });
        Some(out)
    })
    .await
    .map_err(|_| ApiError::internal())?
    .ok_or_else(|| ApiError::missing("not_found_file"))?;
    Ok(Json(
        json!({ "root": root.display().to_string(), "entries": entries }),
    ))
}

async fn file(State(state): State<AppState>, Query(at): Query<At>) -> Result<Response, ApiError> {
    let (_, path) = target(&state, &at).await?;
    let missing = || ApiError::missing("not_found_file");
    let meta = tokio::fs::metadata(&path).await.map_err(|_| missing())?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return Err(missing());
    }
    let data = tokio::fs::read(&path).await.map_err(|_| missing())?;
    let name = FsPath::new(&path)
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let (_, mime) = detect_file_kind(&data[..data.len().min(512)], &name);
    if at.table == Some(1) && is_workbook(&mime, &name) {
        return table_answer(data, at.sheet.unwrap_or(0)).await;
    }
    Ok(serve(data, &name, &mime, at.download == Some(1)))
}
