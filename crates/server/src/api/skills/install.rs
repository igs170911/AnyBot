//! Bringing a skill in (FR-skill-5, FR-skill-6, FR-skill-8): every way in makes
//! a waiting skill and a card; only 「install」 puts it in the library.

use anybot_skills::{github, market, pending, upload};
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use base64::Engine;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

/// Biggest zip taken (the skill itself is limited to 10 MB after unpacking).
const MAX_ZIP: usize = 25 * 1024 * 1024;
/// Biggest folder upload (base64 inflates by a third).
const MAX_FOLDER: usize = 40 * 1024 * 1024;

pub(super) fn routes() -> Router<AppState> {
    use axum::extract::DefaultBodyLimit;
    Router::new()
        .route(
            "/skills/pending/zip",
            post(from_zip).layer(DefaultBodyLimit::max(MAX_ZIP)),
        )
        .route(
            "/skills/pending/folder",
            post(from_folder).layer(DefaultBodyLimit::max(MAX_FOLDER)),
        )
        .route("/skills/pending/github", post(from_remote))
        .route("/skills/pending/url", post(from_remote))
        .route("/skills/pending/market", post(from_market))
        .route("/skills/pending/{id}", get(card).delete(cancel))
        .route("/skills/pending/{id}/file", get(file))
        .route("/skills/pending/{id}/md", put(edit))
        .route("/skills/pending/{id}/install", post(install))
        .route("/skills/market", get(market_list))
        .route("/skills/market/refresh", post(market_refresh))
}

pub(super) fn api(e: anybot_skills::Error) -> ApiError {
    match e {
        anybot_skills::Error::Bad(text) => ApiError::from_coded(StatusCode::BAD_REQUEST, &text),
        anybot_skills::Error::Store(e) => e.into(),
        other => {
            eprintln!("skills: {other}");
            ApiError::internal()
        }
    }
}

/// Make the card of the waiting skill `id` and send it.
async fn show(state: &AppState, id: i64) -> Result<Json<Value>, ApiError> {
    pending::card(state.db(), id)
        .await
        .map_err(api)?
        .map(|c| Json(c.to_json()))
        .ok_or_else(|| ApiError::missing("not_found_pending_skill"))
}

async fn from_zip(State(state): State<AppState>, body: Bytes) -> Result<Json<Value>, ApiError> {
    let files = upload::from_zip(&body).map_err(api)?;
    let id = pending::stage(state.db(), "upload", "", None, files)
        .await
        .map_err(api)?;
    show(&state, id).await
}

#[derive(Deserialize)]
struct Folder {
    files: Vec<FolderFile>,
}

#[derive(Deserialize)]
struct FolderFile {
    path: String,
    /// The bytes, base64.
    data: String,
}

async fn from_folder(
    State(state): State<AppState>,
    Json(body): Json<Folder>,
) -> Result<Json<Value>, ApiError> {
    let mut files = Vec::new();
    for f in body.files {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(f.data.as_bytes())
            .map_err(|_| ApiError::bad("skill_zip_bad"))?;
        files.push((f.path, bytes));
    }
    let id = pending::stage(state.db(), "upload", "", None, upload::from_folder(files))
        .await
        .map_err(api)?;
    show(&state, id).await
}

#[derive(Deserialize)]
struct Remote {
    /// A GitHub address, `owner/repo/path`, or the address of a SKILL.md.
    source: String,
}

async fn from_remote(
    State(state): State<AppState>,
    Json(body): Json<Remote>,
) -> Result<Json<Value>, ApiError> {
    let remote = state.skill_remote();
    let source = github::parse(&body.source, &remote.raw).map_err(api)?;
    let fetched = github::fetch(remote, &source).await.map_err(api)?;
    let reference = body.source.trim().to_owned();
    let id = pending::stage(
        state.db(),
        "github",
        &reference,
        Some(fetched.hash),
        fetched.files,
    )
    .await
    .map_err(api)?;
    show(&state, id).await
}

#[derive(Deserialize)]
struct Key {
    key: String,
}

async fn from_market(
    State(state): State<AppState>,
    Json(body): Json<Key>,
) -> Result<Json<Value>, ApiError> {
    let id = market::stage(state.db(), state.skill_remote(), &body.key)
        .await
        .map_err(api)?
        .ok_or_else(|| ApiError::missing("not_found_market_skill"))?;
    show(&state, id).await
}

async fn card(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Json<Value>, ApiError> {
    show(&state, id).await
}

#[derive(Deserialize)]
struct FileQuery {
    path: String,
}

/// One file of a waiting skill, to look at (a script, say) before installing.
async fn file(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(q): Query<FileQuery>,
) -> Result<Json<Value>, ApiError> {
    let f = pending::file(state.db(), id, &q.path)
        .await
        .map_err(api)?
        .ok_or_else(|| ApiError::missing("not_found_pending_skill"))?;
    let text = String::from_utf8(f.content).ok();
    Ok(Json(json!({ "path": f.path, "text": text })))
}

#[derive(Deserialize)]
struct Text {
    text: String,
}

/// 「Change SKILL.md first」: the card is made again with the new text and its new id sent.
async fn edit(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<Text>,
) -> Result<Json<Value>, ApiError> {
    let new = pending::replace_md(state.db(), id, &body.text)
        .await
        .map_err(api)?
        .ok_or_else(|| ApiError::missing("not_found_pending_skill"))?;
    show(&state, new).await
}

async fn install(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let done = pending::install(state.db(), id)
        .await
        .map_err(api)?
        .ok_or_else(|| ApiError::missing("not_found_pending_skill"))?;
    Ok(Json(json!({
        "id": done.skill_id, "name": done.name, "version": done.version, "updated": done.updated,
    })))
}

async fn cancel(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    if !pending::cancel(state.db(), id).await.map_err(api)? {
        return Err(ApiError::missing("not_found_pending_skill"));
    }
    Ok(Json(json!({ "id": id })))
}

fn entry_json(e: &market::Entry) -> Value {
    json!({
        "key": e.row.key, "name": e.row.name, "description": e.row.description,
        "kind": e.row.kind, "reference": e.row.reference, "state": e.state.word(),
        "skill_id": e.skill_id, "checked_ms": e.row.checked_ms,
    })
}

async fn market_list(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let list = market::list(state.db()).await.map_err(api)?;
    let skills: Vec<Value> = list.iter().map(entry_json).collect();
    Ok(Json(json!({ "skills": skills })))
}

/// Look at the sources again, so 「update available」 is up to date.
async fn market_refresh(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let checked = market::refresh(state.db(), state.skill_remote())
        .await
        .map_err(api)?;
    let list = market::list(state.db()).await.map_err(api)?;
    let skills: Vec<Value> = list.iter().map(entry_json).collect();
    Ok(Json(json!({ "checked": checked, "skills": skills })))
}
