//! `POST /api/workdir/{mkdir,rename,upload}`: create folders, rename items,
//! and upload files inside a Bot's work folder without ever leaving it.

#[cfg(test)]
mod tests;

use std::io::{ErrorKind, Write};
use std::path::{Component, Path, PathBuf};

use anybot_files::{is_private, work_dir};
use anybot_store::NewEvent;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Query, State};
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::delete::{holds_private, locate};
use crate::api::attachments::MAX_FILE_BYTES;
use crate::error::ApiError;
use crate::state::AppState;

/// Longest single file or folder name allowed (in UTF-8 bytes).
const MAX_NAME_BYTES: usize = 255;

pub(super) fn add(r: Router<AppState>) -> Router<AppState> {
    r.route("/workdir/mkdir", post(mkdir))
        .route("/workdir/rename", post(rename))
        .route(
            "/workdir/upload",
            post(upload).layer(DefaultBodyLimit::max(MAX_FILE_BYTES + 1024 * 1024)),
        )
}

#[derive(Deserialize)]
struct NameBody {
    bot: i64,
    machine: Option<String>,
    #[serde(default)]
    path: String,
    name: String,
}

#[derive(Deserialize)]
struct UploadQuery {
    bot: i64,
    machine: Option<String>,
    #[serde(default)]
    path: String,
    name: String,
}

fn check_host(machine: Option<&str>) -> Result<(), ApiError> {
    if machine.is_some_and(|m| m != "host") {
        return Err(ApiError::coded(StatusCode::CONFLICT, "workdir_offline"));
    }
    Ok(())
}

fn op_err(code: &'static str) -> ApiError {
    match code {
        "workdir_exists" => ApiError::coded(StatusCode::CONFLICT, code),
        "not_found_file" => ApiError::missing(code),
        "workdir_outside" | "workdir_root" | "workdir_bad_name" => ApiError::bad(code),
        _ => ApiError::coded(StatusCode::INTERNAL_SERVER_ERROR, code),
    }
}

async fn bot_root(state: &AppState, bot: i64, machine: Option<&str>) -> Result<PathBuf, ApiError> {
    check_host(machine)?;
    if state.db().get_bot(bot).await?.is_none() {
        return Err(ApiError::missing("not_found_bot"));
    }
    work_dir(state.db(), bot, None)
        .await
        .map_err(|_| ApiError::internal())
}

async fn log_change(
    state: &AppState,
    bot: i64,
    action: &str,
    path: &str,
    from: Option<&str>,
) -> Result<(), ApiError> {
    let mut body = json!({ "bot_id": bot, "action": action, "path": path });
    if let Some(prev) = from {
        body["from"] = json!(prev);
    }
    let mut ev = NewEvent::new("workdir.changed", "user", body.to_string());
    ev.bot_id = Some(bot);
    state.db().append(ev).await?;
    Ok(())
}

async fn mkdir(
    State(state): State<AppState>,
    Json(body): Json<NameBody>,
) -> Result<Json<Value>, ApiError> {
    let root = bot_root(&state, body.bot, body.machine.as_deref()).await?;
    let db = state.db().clone();
    let dir = body.path.clone();
    let name = body.name.clone();
    let rel = tokio::task::spawn_blocking(move || {
        create_dir(&root, &dir, &name, &|p| is_private(&db, p))
    })
    .await
    .map_err(|_| ApiError::internal())?
    .map_err(op_err)?;
    log_change(&state, body.bot, "mkdir", &rel, None).await?;
    Ok(Json(json!({ "ok": true, "path": rel, "name": body.name })))
}

async fn rename(
    State(state): State<AppState>,
    Json(body): Json<NameBody>,
) -> Result<Json<Value>, ApiError> {
    let root = bot_root(&state, body.bot, body.machine.as_deref()).await?;
    let db = state.db().clone();
    let raw = body.path.clone();
    let name = body.name.clone();
    let (from, to) = tokio::task::spawn_blocking(move || {
        rename_item(&root, &raw, &name, &|p| is_private(&db, p))
    })
    .await
    .map_err(|_| ApiError::internal())?
    .map_err(op_err)?;
    log_change(&state, body.bot, "rename", &to, Some(&from)).await?;
    Ok(Json(
        json!({ "ok": true, "path": to, "from": from, "name": body.name }),
    ))
}

async fn upload(
    State(state): State<AppState>,
    Query(q): Query<UploadQuery>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let root = bot_root(&state, q.bot, q.machine.as_deref()).await?;
    if body.len() > MAX_FILE_BYTES {
        return Err(
            ApiError::coded(StatusCode::PAYLOAD_TOO_LARGE, "file_too_big")
                .with(&[("name", &q.name)]),
        );
    }
    let db = state.db().clone();
    let dir = q.path.clone();
    let name = q.name.clone();
    let bytes = body.len();
    let rel = tokio::task::spawn_blocking(move || {
        write_upload(&root, &dir, &name, &body, &|p| is_private(&db, p))
    })
    .await
    .map_err(|_| ApiError::internal())?
    .map_err(op_err)?;
    log_change(&state, q.bot, "upload", &rel, None).await?;
    Ok(Json(
        json!({ "ok": true, "path": rel, "name": q.name, "bytes": bytes }),
    ))
}

/// Validate a single file or folder name (no slashes, control chars, `.` or `..`).
pub(super) fn valid_name(raw: &str) -> Result<&str, &'static str> {
    if raw.trim().is_empty()
        || raw == "."
        || raw == ".."
        || raw.len() > MAX_NAME_BYTES
        || raw.chars().any(|c| c == '/' || c == '\\' || c.is_control())
    {
        return Err("workdir_bad_name");
    }
    Ok(raw)
}

/// Resolve a relative directory below `root`, ensuring symlinks never escape it.
fn resolve_dir(
    root: &Path,
    dir: &str,
    create_root: bool,
) -> Result<(PathBuf, PathBuf), &'static str> {
    if create_root && !root.exists() {
        std::fs::create_dir_all(root).map_err(|_| "workdir_op_failed")?;
    }
    let canon_root = root.canonicalize().map_err(|_| "not_found_file")?;
    let mut rel = PathBuf::new();
    for c in Path::new(dir).components() {
        match c {
            Component::Normal(n) => rel.push(n),
            Component::CurDir => {}
            _ => return Err("workdir_outside"),
        }
    }
    let target = canon_root
        .join(&rel)
        .canonicalize()
        .map_err(|_| "not_found_file")?;
    if !target.starts_with(&canon_root) {
        return Err("workdir_outside");
    }
    if !target.is_dir() {
        return Err("not_found_file");
    }
    Ok((canon_root, target))
}

fn rel_string(root: &Path, full: &Path) -> Result<String, &'static str> {
    let rel = full.strip_prefix(root).map_err(|_| "workdir_outside")?;
    let mut parts = Vec::new();
    for c in rel.components() {
        if let Component::Normal(n) = c {
            parts.push(n.to_string_lossy().into_owned());
        }
    }
    Ok(parts.join("/"))
}

/// Create a new folder named `name` inside `dir` under `root`.
pub(super) fn create_dir(
    root: &Path,
    dir: &str,
    name: &str,
    private: &dyn Fn(&Path) -> bool,
) -> Result<String, &'static str> {
    let name = valid_name(name)?;
    let (canon_root, parent) = resolve_dir(root, dir, dir.is_empty())?;
    let dest = parent.join(name);
    if private(&parent) || private(&dest) {
        return Err("workdir_outside");
    }
    if std::fs::symlink_metadata(&dest).is_ok() {
        return Err("workdir_exists");
    }
    std::fs::create_dir(&dest).map_err(|e| {
        if e.kind() == ErrorKind::AlreadyExists {
            "workdir_exists"
        } else {
            "workdir_op_failed"
        }
    })?;
    rel_string(&canon_root, &dest)
}

/// Rename one file, folder or symlink inside `root` without leaving its parent folder.
pub(super) fn rename_item(
    root: &Path,
    raw_path: &str,
    new_name: &str,
    private: &dyn Fn(&Path) -> bool,
) -> Result<(String, String), &'static str> {
    let new_name = valid_name(new_name)?;
    let canon_root = root.canonicalize().map_err(|_| "not_found_file")?;
    let src = locate(&canon_root, raw_path)?;
    if src == canon_root {
        return Err("workdir_root");
    }
    let meta = std::fs::symlink_metadata(&src).map_err(|_| "not_found_file")?;
    if private(&src) || (meta.is_dir() && holds_private(&src, private)) {
        return Err("workdir_outside");
    }
    let Some(parent) = src.parent() else {
        return Err("workdir_root");
    };
    let dst = parent.join(new_name);
    if private(&dst) {
        return Err("workdir_outside");
    }
    if std::fs::symlink_metadata(&dst).is_ok() {
        return Err("workdir_exists");
    }
    std::fs::rename(&src, &dst).map_err(|_| "workdir_op_failed")?;
    Ok((
        rel_string(&canon_root, &src)?,
        rel_string(&canon_root, &dst)?,
    ))
}

/// Atomically create a new uploaded file inside `dir` under `root`, refusing overwrites.
pub(super) fn write_upload(
    root: &Path,
    dir: &str,
    name: &str,
    bytes: &[u8],
    private: &dyn Fn(&Path) -> bool,
) -> Result<String, &'static str> {
    let name = valid_name(name)?;
    let (canon_root, parent) = resolve_dir(root, dir, dir.is_empty())?;
    let dest = parent.join(name);
    if private(&parent) || private(&dest) {
        return Err("workdir_outside");
    }
    if std::fs::symlink_metadata(&dest).is_ok() {
        return Err("workdir_exists");
    }
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&dest)
        .map_err(|e| {
            if e.kind() == ErrorKind::AlreadyExists {
                "workdir_exists"
            } else {
                "workdir_op_failed"
            }
        })?;
    if file.write_all(bytes).is_err() {
        let _ = std::fs::remove_file(&dest);
        return Err("workdir_op_failed");
    }
    rel_string(&canon_root, &dest)
}
