//! `/api/projects`: what the 「寫程式」 page shows: the project folders with
//! their conversations, and the folders of this computer to pick one from.

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use anybot_files::data_dir;
use anybot_store::{Db, Device, ThreadRow};
use anybot_tools::paths::{copied_from, inside, real_path};
use axum::extract::{Query, State};
use axum::routing::{get, put};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::threads::thread_view;
use crate::error::ApiError;
use crate::state::AppState;

/// Conversations read, over all projects.
const THREADS: u32 = 300;
/// Folders listed inside one.
const FOLDERS: usize = 500;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/projects", get(list))
        .route("/projects/folders", get(folders))
        .route("/projects/check", put(set_check))
}

fn name_of(dir: &Path) -> String {
    let name = dir.file_name().unwrap_or(dir.as_os_str());
    name.to_string_lossy().into_owned()
}

/// The project a conversation's folder belongs to: of a copy of its own, the one it is a copy of.
pub(super) fn project_of(dir: &str) -> String {
    copied_from(Path::new(dir)).map_or_else(|| dir.to_owned(), |d| d.to_string_lossy().into_owned())
}

/// Every project, the one worked in last first, each with its conversations.
async fn list(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
) -> Result<Json<Value>, ApiError> {
    // a conversation in a copy of its own is listed with the project it is a copy of
    let mut projects: Vec<(String, Vec<(ThreadRow, bool)>)> = Vec::new();
    for row in state.db().project_threads(THREADS, &device.id).await? {
        let dir = row.thread.project_dir.clone().unwrap_or_default();
        let first = copied_from(Path::new(&dir)).map(|d| d.to_string_lossy().into_owned());
        let (own, dir) = (first.is_some(), first.unwrap_or(dir));
        match projects.iter_mut().find(|(d, _)| *d == dir) {
            Some((_, rows)) => rows.push((row, own)),
            None => projects.push((dir, vec![(row, own)])),
        }
    }
    let mut out = Vec::new();
    for (dir, rows) in projects {
        let threads: Vec<Value> = rows
            .iter()
            .map(|(r, own)| {
                let mut v = thread_view(&r.thread, state.agent().state_of(r.thread.id));
                v["unread"] = json!(r.unread);
                v["failed"] = json!(r.failed);
                v["own"] = json!(own);
                v
            })
            .collect();
        let there = tokio::fs::metadata(&dir).await.is_ok_and(|m| m.is_dir());
        let at = Path::new(&dir);
        let git = at.ancestors().any(|d| d.join(".git").exists());
        let check = state.db().project_check(dir.clone()).await?;
        out.push(json!({
            "dir": dir, "name": name_of(at), "there": there, "git": git, "check": check,
            "threads": threads,
        }));
    }
    Ok(Json(json!({ "projects": out })))
}

/// The folder a person named, as it is on the disk: `~` filled in, links followed.
fn folder(raw: &str) -> Result<PathBuf, ApiError> {
    let missing = || ApiError::bad("project_missing").with(&[("path", raw)]);
    let home = std::env::home_dir().ok_or_else(missing)?;
    let path = real_path(raw.trim(), &home, &home);
    if raw.trim().is_empty() || !path.is_dir() {
        return Err(missing());
    }
    Ok(path)
}

/// The folder a new conversation is to work in. Not AnyBot's own data, and not
/// one that holds everything (`/`, the home folder): what the Bot may do in
/// its work folder it could then do everywhere.
pub(super) fn project_folder(db: &Db, raw: &str) -> Result<String, ApiError> {
    let path = folder(raw)?;
    if inside(&path, &data_dir(db), cfg!(target_os = "macos")) {
        return Err(ApiError::bad("project_own"));
    }
    let home = std::env::home_dir().map(|h| real_path("~", &h, &h));
    if home.is_some_and(|h| h.starts_with(&path)) {
        return Err(ApiError::bad("project_wide"));
    }
    Ok(path.to_string_lossy().into_owned())
}

/// Longest command that runs after changes, in characters.
const MAX_CHECK: usize = 500;

#[derive(Deserialize)]
struct SetCheck {
    dir: String,
    /// Empty: none any more.
    command: String,
}

/// Which command runs when a Bot says it is done changing the project. It goes through the
/// permission gate each time, like a command of the Bot's own.
async fn set_check(
    State(state): State<AppState>,
    Json(b): Json<SetCheck>,
) -> Result<Json<Value>, ApiError> {
    let dir = project_folder(state.db(), &b.dir)?;
    let command = b.command.trim();
    if command.chars().count() > MAX_CHECK || command.contains(['\n', '\r']) {
        return Err(ApiError::bad("project_check_line").with(&[("n", &MAX_CHECK.to_string())]));
    }
    state
        .db()
        .set_project_check(dir, command.to_owned())
        .await?;
    Ok(Json(json!({ "command": command })))
}

#[derive(Deserialize)]
struct Look {
    #[serde(default)]
    path: String,
}

/// The folders inside `path` (the home folder when empty); hidden ones are left out.
async fn folders(
    State(state): State<AppState>,
    Query(q): Query<Look>,
) -> Result<Json<Value>, ApiError> {
    let raw = if q.path.trim().is_empty() {
        "~"
    } else {
        &q.path
    };
    let path = folder(raw)?;
    let ready = project_folder(state.db(), raw).is_ok();
    let own = data_dir(state.db());
    let up = path.parent().map(|p| p.display().to_string());
    let at = path.clone();
    let inner = tokio::task::spawn_blocking(move || {
        let mut names: Vec<String> = std::fs::read_dir(&at)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().is_dir() && e.path() != own)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| !n.starts_with('.'))
            .collect();
        names.sort_by_key(|n| n.to_lowercase());
        names.truncate(FOLDERS);
        names
    })
    .await
    .map_err(|_| ApiError::internal())?;
    Ok(Json(json!({
        "path": path.display().to_string(), "up": up, "folders": inner, "ready": ready,
    })))
}
