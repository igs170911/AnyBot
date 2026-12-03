//! `/api/files`: the files page, one file's details, and its bytes.

mod archive;
mod content;
mod office;
mod office_text;
mod sheet;
#[cfg(test)]
mod tests;

use anybot_store::{Device, FileFilter, FileRow};
use axum::extract::{Path, Query, State};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

pub(super) use content::serve;
pub(super) use sheet::{answer as table_answer, is_workbook};

use crate::error::ApiError;
use crate::state::AppState;

const PAGE: u32 = 60;
const MAX_PAGE: u32 = 200;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/files", get(list))
        .route("/files/usage", get(usage))
        .route("/files/{id}", get(one))
        .route("/files/{id}/content", get(bytes))
}

/// How a file is described to the page.
pub(crate) fn view(f: &FileRow) -> Value {
    json!({
        "id": f.id, "name": f.name, "bytes": f.bytes, "mime": f.mime, "kind": f.kind,
        "dir": f.dir, "bot_id": f.bot_id, "thread_id": f.thread_id, "machine": f.machine,
        "created_ms": f.created_ms, "sha12": f.sha256.chars().take(12).collect::<String>(),
        "viewed": f.viewed,
    })
}

#[derive(Deserialize)]
struct ListQuery {
    kind: Option<String>,
    bot: Option<i64>,
    thread: Option<i64>,
    dir: Option<String>,
    from: Option<i64>,
    to: Option<i64>,
    q: Option<String>,
    after: Option<i64>,
    limit: Option<u32>,
}

async fn list(
    State(state): State<AppState>,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, ApiError> {
    let limit = q.limit.unwrap_or(PAGE).clamp(1, MAX_PAGE);
    let keep = |s: Option<String>| s.filter(|s| !s.is_empty() && s != "all");
    let filter = FileFilter {
        kind: keep(q.kind),
        bot_id: q.bot,
        thread_id: q.thread,
        dir: keep(q.dir),
        from_ms: q.from,
        to_ms: q.to,
        query: q.q,
        after: q.after,
    };
    let rows = state.db().list_files(filter, limit).await?;
    let next = (rows.len() == limit as usize)
        .then(|| rows.last().map(|f| f.n))
        .flatten();
    let files: Vec<Value> = rows.iter().map(view).collect();
    Ok(Json(json!({ "files": files, "next": next })))
}

async fn usage(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let u = state.db().files_usage().await?;
    let biggest: Vec<Value> = u
        .biggest
        .iter()
        .map(|(name, bytes)| json!({ "name": name, "bytes": bytes }))
        .collect();
    Ok(Json(
        json!({ "bytes": u.bytes, "files": u.files, "biggest": biggest }),
    ))
}

async fn found(state: &AppState, id: &str) -> Result<FileRow, ApiError> {
    state
        .db()
        .get_file(id)
        .await?
        .ok_or_else(|| ApiError::missing("not_found_file"))
}

async fn one(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let f = found(&state, &id).await?;
    let views: Vec<Value> = state
        .db()
        .file_views(&id)
        .await?
        .iter()
        .map(|(device, at_ms)| json!({ "device": device, "at_ms": at_ms }))
        .collect();
    Ok(Json(json!({ "file": view(&f), "views": views })))
}

#[derive(Deserialize)]
struct BytesQuery {
    /// `1` to save instead of show (also counts as seen).
    download: Option<u8>,
    /// `1` when the person opened it (the second tick); a thumbnail does not.
    view: Option<u8>,
    /// `1` for a workbook as a table (JSON), with `sheet` the number of the sheet.
    table: Option<u8>,
    sheet: Option<usize>,
    /// `1` for a zip's entries (JSON).
    zip: Option<u8>,
    /// `1` for how to show an Office file (JSON), `pdf` for the PDF made of it.
    office: Option<String>,
}

async fn bytes(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    Path(id): Path<String>,
    Query(q): Query<BytesQuery>,
) -> Result<Response, ApiError> {
    let f = found(&state, &id).await?;
    let data = tokio::fs::read(state.db().file_path(&f))
        .await
        .map_err(|_| ApiError::missing("not_found_file"))?;
    let download = q.download == Some(1);
    if download || q.view == Some(1) {
        state.db().record_file_view(&id, &device.id).await?;
    }
    if q.table == Some(1) && sheet::is_workbook(&f.mime, &f.name) {
        return sheet::answer(data, q.sheet.unwrap_or(0)).await;
    }
    if q.zip == Some(1) {
        return archive::answer(data).await;
    }
    if let Some(mode) = q.office.as_deref().filter(|_| office::is_office(&f.name)) {
        return office::answer(state.db(), &f, data, mode == "pdf").await;
    }
    Ok(serve(data, &f.name, &f.mime, download))
}
