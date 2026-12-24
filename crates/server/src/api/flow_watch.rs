//! A workflow that watches a web page: its last look
//! (`GET /api/flows/{id}/watch`), and what a page shows right now, for the
//! person filling in the address (`POST /api/flows/watch/look`).

use anybot_flows::{Watch, sees};
use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

/// Most lines, and characters of a line, a look shows.
const SHOWN: usize = 12;
const LINE: usize = 200;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/flows/{id}/watch", get(last))
        .route("/flows/watch/look", post(look))
}

/// The last look; `null` before the first one.
async fn last(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Json<Value>, ApiError> {
    let row = state.db().flow_watch(id).await?;
    let look = row.map(|r| {
        json!({ "url": r.url, "words": r.words, "checked_ms": r.checked_ms,
                "changed_ms": r.changed_ms, "why": r.why })
    });
    let timer = super::flow_schedule::schedule_view(&state, id).await?;
    Ok(Json(json!({ "last": look, "schedule": timer })))
}

/// 「現在看一次」: the first lines that count, and how many there are. Nothing is kept.
async fn look(
    State(state): State<AppState>,
    Json(watch): Json<Watch>,
) -> Result<Json<Value>, ApiError> {
    let url = watch
        .address()
        .ok_or_else(|| ApiError::bad("flow_page_unreachable"))?;
    let page = state.watched_pages().look(&url).await.map_err(|why| {
        let (code, params) = crate::flow_hands::unread(&why);
        let with: Vec<(&str, &str)> = params
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(k, v)| Some((k.as_str(), v.as_str()?)))
            .collect();
        ApiError::bad(code).with(&with)
    })?;
    let seen = sees(&page, &watch.words);
    let lines: Vec<String> = seen
        .iter()
        .take(SHOWN)
        .map(|l| l.chars().take(LINE).collect())
        .collect();
    Ok(Json(json!({ "lines": lines, "total": seen.len() })))
}

#[cfg(test)]
#[path = "flows/watch_tests.rs"]
mod tests;
