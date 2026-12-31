//! `/api/threads/{id}/repo` and `/api/projects/clone`: the project's own git, for the buttons of
//! 「寫程式」: a copy for one conversation, a commit, a pull request with its checks, and getting a
//! project from GitHub. Only a person's press gets here; what a Bot runs goes through the gate.

mod copies;
#[cfg(test)]
mod tests;

use std::path::Path as FsPath;

use anybot_files::repo::{Pull, Repo, RepoError, RepoState, Source, clone};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::changes::quiet;
use crate::error::ApiError;
use crate::state::AppState;

pub(crate) use copies::drop_left_copies;
pub(super) use copies::own_copy;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/threads/{id}/repo", get(show))
        .route("/threads/{id}/repo/commit", post(commit))
        .route("/threads/{id}/repo/pull", get(pull).post(propose))
        .route("/projects/clone", post(get_project))
}

fn refused(e: &RepoError) -> ApiError {
    ApiError::coded(StatusCode::CONFLICT, e.code()).with(&[("why", e.why())])
}

/// The repository the conversation works in.
async fn repo(state: &AppState, id: i64) -> Result<Repo, ApiError> {
    let dir = state.db().thread_project(id).await?;
    let dir = dir.filter(|d| FsPath::new(d).is_dir());
    let dir = dir.ok_or_else(|| ApiError::clash("project_none"))?;
    Repo::of(FsPath::new(&dir)).await.map_err(|e| refused(&e))
}

async fn show(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<RepoState>, ApiError> {
    let got = repo(&state, id).await?.state().await;
    got.map(Json).map_err(|e| refused(&e))
}

#[derive(Deserialize)]
struct Commit {
    message: String,
    files: Vec<String>,
}

async fn commit(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(b): Json<Commit>,
) -> Result<Json<Value>, ApiError> {
    let message = b.message.trim();
    if message.is_empty() {
        return Err(ApiError::bad("repo_no_message"));
    }
    // half of what a Bot is writing must not be committed
    quiet(&state, id).await?;
    let done = repo(&state, id).await?.commit(message, &b.files).await;
    Ok(Json(json!({ "commit": done.map_err(|e| refused(&e))? })))
}

/// The branch on GitHub for work a conversation did right on the main branch.
fn spare(id: i64) -> String {
    format!("anybot/chat-{id}")
}

async fn pull(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Option<Pull>>, ApiError> {
    let got = repo(&state, id).await?.pull(&spare(id)).await;
    got.map(Json).map_err(|e| refused(&e))
}

#[derive(Deserialize)]
struct Propose {
    title: String,
    #[serde(default)]
    body: String,
}

async fn propose(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(b): Json<Propose>,
) -> Result<Json<Pull>, ApiError> {
    let title = b.title.trim();
    if title.is_empty() {
        return Err(ApiError::bad("repo_no_message"));
    }
    // half of what a Bot is writing must not be pushed or opened as a pull request
    quiet(&state, id).await?;
    let repo = repo(&state, id).await?;
    let done = repo.propose(&spare(id), title, b.body.trim()).await;
    done.map(Json).map_err(|e| refused(&e))
}

#[derive(Deserialize)]
struct Address {
    url: String,
}

/// Get a project from GitHub into a folder of its own; one that is there already is used.
async fn get_project(Json(b): Json<Address>) -> Result<Json<Value>, ApiError> {
    let bad = || ApiError::bad("repo_bad_url").with(&[("url", b.url.trim())]);
    let from = Source::read(&b.url).ok_or_else(bad)?;
    let base = copies::place("projects")?;
    let dir = clone(&from, &base).await.map_err(|e| refused(&e))?;
    Ok(Json(json!({ "path": dir.display().to_string() })))
}
