//! `POST /api/workdir/delete`: remove files and folders from a Bot's work
//! folder, only ever from inside it.

#[cfg(test)]
mod tests;

use std::path::{Component, Path, PathBuf};

use anybot_files::{is_private, work_dir};
use anybot_store::NewEvent;
use axum::extract::State;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

/// Most paths one request may remove.
const MAX_PATHS: usize = 500;

#[derive(Deserialize)]
pub(super) struct Body {
    bot: i64,
    machine: Option<String>,
    #[serde(default)]
    paths: Vec<String>,
}

/// The outcome for one path: `Ok` when it is gone, else a code.
type Outcome = Result<(), &'static str>;

pub(super) fn add(r: Router<AppState>) -> Router<AppState> {
    r.route("/workdir/delete", axum::routing::post(delete))
}

async fn delete(
    State(state): State<AppState>,
    Json(body): Json<Body>,
) -> Result<Json<Value>, ApiError> {
    if body.machine.as_deref().is_some_and(|m| m != "host") {
        return Err(ApiError::coded(
            axum::http::StatusCode::CONFLICT,
            "workdir_offline",
        ));
    }
    if body.paths.is_empty() || body.paths.len() > MAX_PATHS {
        return Err(ApiError::bad("workdir_paths"));
    }
    if state.db().get_bot(body.bot).await?.is_none() {
        return Err(ApiError::missing("not_found_bot"));
    }
    let root = work_dir(state.db(), body.bot, None)
        .await
        .map_err(|_| ApiError::internal())?;
    let root = root.canonicalize().unwrap_or(root);
    let db = state.db().clone();
    let paths = body.paths.clone();
    let outcomes =
        tokio::task::spawn_blocking(move || remove_all(&root, &paths, &|p| is_private(&db, p)))
            .await
            .map_err(|_| ApiError::internal())?;
    let gone: Vec<&String> = body
        .paths
        .iter()
        .zip(&outcomes)
        .filter(|(_, o)| o.is_ok())
        .map(|(p, _)| p)
        .collect();
    if !gone.is_empty() {
        let mut ev = NewEvent::new(
            "workdir.deleted",
            "user",
            json!({ "bot_id": body.bot, "paths": gone }).to_string(),
        );
        ev.bot_id = Some(body.bot);
        state.db().append(ev).await?;
    }
    let results: Vec<Value> = body
        .paths
        .iter()
        .zip(&outcomes)
        .map(|(p, o)| match o {
            Ok(()) => json!({ "path": p, "ok": true }),
            Err(code) => json!({ "path": p, "ok": false, "code": code }),
        })
        .collect();
    Ok(Json(json!({ "results": results })))
}

/// Remove each of `raw` (relative to `root`); one failing never stops the
/// others. `private` says which paths are AnyBot's own and never touched.
pub(super) fn remove_all(
    root: &Path,
    raw: &[String],
    private: &dyn Fn(&Path) -> bool,
) -> Vec<Outcome> {
    raw.iter().map(|r| remove_one(root, r, private)).collect()
}

/// The path to remove: `raw` below `root`, the last name not followed when it
/// is a link. Anything that is the folder itself or leaves it is refused.
pub(super) fn locate(root: &Path, raw: &str) -> Result<PathBuf, &'static str> {
    let mut rel = PathBuf::new();
    for c in Path::new(raw).components() {
        match c {
            Component::Normal(n) => rel.push(n),
            Component::CurDir => {}
            _ => return Err("workdir_outside"),
        }
    }
    let Some(name) = rel.file_name().map(ToOwned::to_owned) else {
        return Err("workdir_root");
    };
    // folders on the way are real ones: links among them are followed, and
    // the result has to stay inside
    let parent = root.join(rel.parent().unwrap_or(Path::new("")));
    let parent = parent.canonicalize().map_err(|_| "not_found_file")?;
    if !parent.starts_with(root) {
        return Err("workdir_outside");
    }
    Ok(parent.join(name))
}

fn remove_one(root: &Path, raw: &str, private: &dyn Fn(&Path) -> bool) -> Outcome {
    let path = locate(root, raw)?;
    if path == root {
        return Err("workdir_root");
    }
    let meta = std::fs::symlink_metadata(&path).map_err(|_| "not_found_file")?;
    if private(&path) || (meta.is_dir() && holds_private(&path, private)) {
        return Err("workdir_outside");
    }
    let done = if meta.is_dir() {
        std::fs::remove_dir_all(&path)
    } else {
        // a link goes, never what it points at
        std::fs::remove_file(&path)
    };
    done.map_err(|_| "workdir_delete_failed")
}

/// Whether anything inside the folder `dir` is private (links not followed).
pub(super) fn holds_private(dir: &Path, private: &dyn Fn(&Path) -> bool) -> bool {
    let Ok(read) = std::fs::read_dir(dir) else {
        return false;
    };
    read.flatten().any(|e| {
        let p = e.path();
        private(&p)
            || (e.file_type().is_ok_and(|t| t.is_dir() && !t.is_symlink())
                && holds_private(&p, private))
    })
}
