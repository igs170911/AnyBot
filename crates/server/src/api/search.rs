//! `/api/search`: find what was said in any thread.

#[cfg(test)]
mod tests;

use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

/// Results when the client does not say.
const DEFAULT_LIMIT: u32 = 30;
/// Most results.
const MAX_LIMIT: u32 = 100;
/// Longest query, in characters.
const MAX_QUERY: usize = 100;

pub fn routes() -> Router<AppState> {
    Router::new().route("/search", get(search))
}

#[derive(Deserialize)]
struct SearchQuery {
    #[serde(default)]
    q: String,
    bot: Option<i64>,
    limit: Option<u32>,
}

async fn search(
    State(state): State<AppState>,
    Query(q): Query<SearchQuery>,
) -> Result<Json<Value>, ApiError> {
    if q.q.chars().count() > MAX_QUERY {
        return Err(ApiError::bad_request("搜尋的字太多了"));
    }
    let limit = q.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let hits = state
        .agent()
        .search(&q.q, q.bot, limit)
        .await
        .map_err(|e| match e {
            anybot_agent::Error::Store(e) => e.into(),
            _ => ApiError::internal(),
        })?;
    let names = state
        .agent()
        .search_names(&q.q, q.bot, limit)
        .await
        .map_err(|_| ApiError::internal())?;
    let titles = names.iter().map(|h| {
        json!({
            "kind": "title",
            "bot_id": h.bot_id,
            "thread_id": h.thread_id,
            "thread_title": h.thread_title,
            "seq": Value::Null,
            "snippet": "",
        })
    });
    let results: Vec<Value> = titles
        .chain(hits.iter().map(|h| {
            json!({
                "kind": "message",
                "bot_id": h.bot_id,
                "thread_id": h.thread_id,
                "thread_title": h.thread_title,
                "seq": h.seq,
                "snippet": h.snippet,
            })
        }))
        .collect();
    Ok(Json(json!({ "results": results })))
}
