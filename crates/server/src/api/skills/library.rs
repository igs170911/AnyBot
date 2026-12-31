//! One skill of the library: what the skills page shows of it, editing it into
//! a new version, going back, the diff of two versions, delete and undelete, and the zip.

use anybot_skills::{diff, library, trust};
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use serde::Deserialize;
use serde_json::{Value, json};

use super::install::api;
use crate::error::ApiError;
use crate::state::AppState;

fn missing() -> ApiError {
    ApiError::missing("not_found_skill")
}

fn is_script(path: &str) -> bool {
    path.starts_with("scripts/")
}

/// Everything the page of one skill shows.
pub(super) async fn detail(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let db = state.db();
    let s = db.skill_get(id).await?.ok_or_else(missing)?;
    let files: Vec<Value> = db
        .skill_files(id, None)
        .await?
        .iter()
        .map(|f| json!({ "path": f.path, "size": f.content.len(), "script": is_script(&f.path) }))
        .collect();
    let versions: Vec<Value> = db
        .skill_versions(id)
        .await?
        .iter()
        .map(|v| json!({ "version": v.version, "created_ms": v.created_ms, "note": v.note }))
        .collect();
    let bots: Vec<Value> = library::who_knows(db, id)
        .await
        .map_err(api)?
        .into_iter()
        .map(|(id, name)| json!({ "id": id, "name": name }))
        .collect();
    let uses: Vec<Value> = db
        .skill_use_log(id, 20)
        .await?
        .iter()
        .map(|u| {
            json!({
                "bot_id": u.bot_id,
                "thread_id": u.thread_id,
                "used_ms": u.used_ms,
                "version": u.skill_version,
                "outcome": u.outcome,
            })
        })
        .collect();
    let stats = db.skill_stats(id).await?;
    let (manual, slash_visible) = anybot_skills::slash_visibility(db, &s).await;
    let data = anybot_tools::paths::data_dir(db);
    let t = trust::shared::status(db, &data, id).await.map_err(api)?;
    let tools = trust::allowed_tools(db, id).await.map_err(api)?;
    Ok(Json(json!({
        "skill": {
            "id": s.id, "name": s.name, "description": s.description, "source": s.source,
            "enabled": s.enabled, "version": s.version, "uses": s.uses, "scripts": s.scripts,
            "last_used_ms": s.last_used_ms, "last_thread_id": s.last_thread_id,
            "deleted_ms": s.deleted_ms, "manual": manual, "slash_visible": slash_visible,
            "stats": super::stats_json(&stats),
        },
        "files": files,
        "versions": versions,
        "bots": bots,
        "uses": uses,
        "trust": t.map(|t| json!({ "total": t.total, "trusted": t.trusted })),
        "tools": tools,
    })))
}

#[derive(Deserialize)]
pub(super) struct FileQuery {
    path: String,
    version: Option<i64>,
}

/// One file of a version, to read (a script, say) or to edit.
pub(super) async fn file(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(q): Query<FileQuery>,
) -> Result<Json<Value>, ApiError> {
    let db = state.db();
    let f = db
        .skill_files(id, q.version)
        .await?
        .into_iter()
        .find(|f| f.path == q.path)
        .ok_or_else(missing)?;
    Ok(Json(
        json!({ "path": f.path, "text": String::from_utf8(f.content).ok() }),
    ))
}

#[derive(Deserialize)]
pub(super) struct Md {
    text: String,
}

fn saved(id: i64, version: i64) -> Json<Value> {
    Json(json!({ "id": id, "version": version }))
}

/// Edit `SKILL.md`: it is kept as the next version (FR-skill-4).
pub(super) async fn edit(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(b): Json<Md>,
) -> Result<Json<Value>, ApiError> {
    let (id, v) = library::edit_md(state.db(), id, &b.text)
        .await
        .map_err(api)?
        .ok_or_else(missing)?;
    Ok(saved(id, v))
}

#[derive(Deserialize)]
pub(super) struct Version {
    version: i64,
}

/// Go back to an older version; it becomes a new version (FR-skill-22).
pub(super) async fn restore(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(b): Json<Version>,
) -> Result<Json<Value>, ApiError> {
    let (id, v) = library::restore(state.db(), id, b.version)
        .await
        .map_err(api)?
        .ok_or_else(missing)?;
    Ok(saved(id, v))
}

#[derive(Deserialize)]
pub(super) struct DiffQuery {
    from: i64,
    to: i64,
}

/// What differs between two versions, file by file.
pub(super) async fn changes(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(q): Query<DiffQuery>,
) -> Result<Json<Value>, ApiError> {
    let db = state.db();
    if db.skill_get(id).await?.is_none() {
        return Err(missing());
    }
    let old = db.skill_files(id, Some(q.from)).await?;
    let new = db.skill_files(id, Some(q.to)).await?;
    let list: Vec<Value> = diff::changes(&old, &new)
        .iter()
        .map(|c| json!({ "path": c.path, "kind": c.kind.word(), "lines": c.lines }))
        .collect();
    Ok(Json(json!({ "from": q.from, "to": q.to, "changes": list })))
}

/// Move a skill to the recently deleted.
pub(super) async fn delete(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let name = state.db().skill_get(id).await?.map(|s| s.name);
    if !state.db().skill_delete(id).await? {
        return Err(missing());
    }
    if let Some(name) = name {
        anybot_skills::trust::forget(state.db(), &name)
            .await
            .map_err(super::install::api)?;
    }
    Ok(Json(json!({ "id": id })))
}

/// Bring a deleted skill back.
pub(super) async fn undelete(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    if !state.db().skill_undelete(id).await? {
        return Err(missing());
    }
    Ok(Json(json!({ "id": id })))
}

/// The skill as a zip (FR-skill-21): what 「upload a zip」 takes back.
pub(super) async fn export(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, ApiError> {
    let db = state.db();
    let s = db.skill_get(id).await?.ok_or_else(missing)?;
    let files = db.skill_files(id, None).await?;
    let bytes = library::export_zip(&s.name, &files).map_err(api)?;
    let mut res =
        crate::api::files::serve(bytes, &format!("{}.zip", s.name), "application/zip", true);
    *res.status_mut() = StatusCode::OK;
    Ok(res)
}
