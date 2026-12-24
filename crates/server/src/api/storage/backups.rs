//! `/api/backups`: the list and how the last one went, back up now, download
//! one, upload one, and restore (FR-set-22 to 24). The 24 recovery words only
//! ever come in a request body; they are never logged or sent back.

#[cfg(test)]
mod tests;

use std::io::Write;
use std::path::PathBuf;

use axum::body::{Body, Bytes};
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::StreamExt;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::backup::{all_backups, back_up, chosen_dir, default_dir, last_run};
use crate::error::ApiError;
use crate::state::AppState;

/// The name an uploaded file is restored by.
const UPLOAD: &str = "upload";
/// Where an uploaded file waits, in the data folder.
const UPLOAD_FILE: &str = "restore-upload.db";
/// Bytes per chunk of a download.
const CHUNK: usize = 256 * 1024;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/backups", get(list).post(now))
        .route("/backups/file/{name}", get(download))
        .route(
            "/backups/upload",
            post(upload).layer(DefaultBodyLimit::disable()),
        )
        .route("/backups/restore", post(restore))
}

fn item(b: &anybot_store::BackupInfo, weekly: bool) -> Value {
    json!({ "name": b.name, "at_ms": b.at_ms, "bytes": b.bytes, "weekly": weekly })
}

async fn list(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let db = state.db();
    let items: Vec<Value> = all_backups(db)
        .await
        .iter()
        .map(|(b, w)| item(b, *w))
        .collect();
    Ok(Json(json!({
        "items": items,
        "running": state.run().chores().backing_up(),
        "last": last_run(db).await,
        "dir": chosen_dir(db).await.display().to_string(),
        "default_dir": default_dir(db).display().to_string(),
    })))
}

/// Starts a backup and answers at once: a large database takes seconds. The list says while it
/// is `running`, and how it went is the `last` run.
async fn now(State(state): State<AppState>) -> (StatusCode, Json<Value>) {
    state.run().chores().back_up(state.db());
    (StatusCode::ACCEPTED, Json(json!({ "running": true })))
}

/// A listed backup by its name (only listed ones: a name is never a path).
async fn find(state: &AppState, name: &str) -> Result<PathBuf, ApiError> {
    if name == UPLOAD {
        let p = state.db().data_dir().join(UPLOAD_FILE);
        if p.exists() {
            return Ok(p);
        }
    }
    all_backups(state.db())
        .await
        .into_iter()
        .find(|(b, _)| b.name == name)
        .map(|(b, _)| b.path)
        .ok_or_else(|| ApiError::missing("backup_not_found"))
}

/// Removes the scratch file of a download when the download is over, however it ends.
struct Scratch(Option<PathBuf>);

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Some(p) = &self.0 {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// What a download sends: a compressed backup needs the files kept beside it, which a
/// person who takes it to another computer does not have, so it is sent as one plain
/// file with its files in it (the form `restore` and `upload` always took).
async fn portable(
    state: &AppState,
    path: PathBuf,
    name: &str,
) -> Result<(PathBuf, Scratch, String), ApiError> {
    if !anybot_store::is_compressed(&path) {
        return Ok((path, Scratch(None), name.to_owned()));
    }
    let tmp = state.db().data_dir().join(format!(".download-{name}.part"));
    let (from, to) = (path, tmp.clone());
    let made = tokio::task::spawn_blocking(move || anybot_store::export_portable(&from, &to))
        .await
        .map_err(|_| ApiError::internal())?;
    let guard = Scratch(Some(tmp.clone()));
    made.map_err(|_| ApiError::internal())?;
    let shown = name.strip_suffix(".zst").unwrap_or(name).to_owned();
    Ok((tmp, guard, shown))
}

async fn download(
    State(state): State<AppState>,
    Path(name): Path<String>,
) -> Result<Response, ApiError> {
    let path = find(&state, &name).await?;
    let (path, scratch, name) = portable(&state, path, &name).await?;
    let (tx, rx) = tokio::sync::mpsc::channel::<std::io::Result<Bytes>>(4);
    std::thread::spawn(move || {
        use std::io::Read;
        let _scratch = scratch;
        let mut f = match std::fs::File::open(&path) {
            Ok(f) => f,
            Err(e) => {
                let _ = tx.blocking_send(Err(e));
                return;
            }
        };
        let mut buf = vec![0u8; CHUNK];
        loop {
            match f.read(&mut buf) {
                Ok(0) => return,
                Ok(n) => {
                    if tx
                        .blocking_send(Ok(Bytes::copy_from_slice(&buf[..n])))
                        .is_err()
                    {
                        return;
                    }
                }
                Err(e) => {
                    let _ = tx.blocking_send(Err(e));
                    return;
                }
            }
        }
    });
    let stream = futures_util::stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|chunk| (chunk, rx))
    });
    Ok((
        [
            (header::CONTENT_TYPE, "application/vnd.sqlite3".to_owned()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}\""),
            ),
            (header::CACHE_CONTROL, "no-store".to_owned()),
        ],
        Body::from_stream(stream),
    )
        .into_response())
}

/// Keep an uploaded file aside and check it; it is restored by the name `upload`.
async fn upload(State(state): State<AppState>, body: Body) -> Result<Json<Value>, ApiError> {
    let dir = state.db().data_dir();
    let part = dir.join(format!("{UPLOAD_FILE}.part"));
    let fail = |_| ApiError::bad("backup_not_db");
    let mut file = std::fs::File::create(&part).map_err(|_| ApiError::internal())?;
    let mut stream = body.into_data_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| ApiError::bad("backup_not_db"))?;
        file.write_all(&chunk).map_err(fail)?;
    }
    file.sync_all().map_err(fail)?;
    drop(file);
    let checked = {
        let part = part.clone();
        tokio::task::spawn_blocking(move || anybot_store::inspect(&part))
            .await
            .map_err(|_| ApiError::internal())?
    };
    let c = match checked {
        Ok(c) => c,
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            return Err(e.into());
        }
    };
    let dest = dir.join(UPLOAD_FILE);
    std::fs::rename(&part, &dest).map_err(|_| ApiError::internal())?;
    let bytes = std::fs::metadata(&dest).map_or(0, |m| m.len());
    Ok(Json(
        json!({ "name": UPLOAD, "at_ms": c.at_ms, "bytes": bytes, "weekly": false }),
    ))
}

#[derive(Deserialize)]
struct RestoreBody {
    name: String,
    #[serde(default)]
    words: Option<String>,
}

/// Check the backup, find the key that opens it, get it ready, back up what
/// is here now, then restart to swap it in. Nothing changes on a refusal.
async fn restore(
    State(state): State<AppState>,
    Json(body): Json<RestoreBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let path = find(&state, &body.name).await?;
    let checked = {
        let p = path.clone();
        tokio::task::spawn_blocking(move || anybot_store::inspect(&p))
            .await
            .map_err(|_| ApiError::internal())??
    };
    let key = if state.vault().opens_backup(&checked).await? {
        None
    } else {
        let words = body.words.as_deref().unwrap_or("").trim();
        if words.is_empty() {
            return Err(ApiError::clash("restore_need_key"));
        }
        Some(anybot_store::backup_key(words, &checked)?)
    };
    let data = state.db().data_dir();
    {
        let (data, path) = (data.clone(), path.clone());
        tokio::task::spawn_blocking(move || {
            anybot_store::stage_restore(&data, &path, key.as_ref())
        })
        .await
        .map_err(|_| ApiError::internal())??;
    }
    // what is here now goes into a backup first; without it, no restore
    if let Err(e) = back_up(state.db(), false).await {
        let _ = std::fs::remove_dir_all(data.join(anybot_store::RESTORE_DIR));
        return Err(e.into());
    }
    let ev = json!({ "at_ms": checked.at_ms, "with_key": key.is_some() });
    state
        .db()
        .append(anybot_store::NewEvent::new(
            "backup.restore",
            "system",
            ev.to_string(),
        ))
        .await?;
    // the same restart as 「重新啟動」: this answer still goes out first
    state.run().request_restart();
    Ok((StatusCode::ACCEPTED, Json(json!({ "restarting": true }))))
}
