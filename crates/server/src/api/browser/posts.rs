//! `/api/browser/posts`: what the browser profiles sent, by Bot, site and date (FR-br-22).

use anybot_store::PostFilter;
use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/browser/posts", get(list))
}

#[derive(Deserialize)]
struct PostQuery {
    bot: Option<i64>,
    site: Option<String>,
    /// Not before this time (ms).
    from: Option<i64>,
    /// Before this time (ms).
    to: Option<i64>,
    limit: Option<i64>,
}

async fn list(
    State(state): State<AppState>,
    Query(q): Query<PostQuery>,
) -> Result<Json<Value>, ApiError> {
    let filter = PostFilter {
        bot_id: q.bot,
        site: q
            .site
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty()),
        from_ms: q.from,
        to_ms: q.to,
        limit: Some(q.limit.unwrap_or(100)),
        ..Default::default()
    };
    let rows = state.db().browser_posts(filter).await?;
    let posts: Vec<Value> = rows
        .iter()
        .map(|p| {
            json!({
                "id": p.id, "profile_id": p.profile_id, "bot_id": p.bot_id,
                "thread_id": p.thread_id, "site": p.site, "post_url": p.post_url,
                "sent_url": p.sent_url, "text": p.text, "created_ms": p.created_ms,
            })
        })
        .collect();
    Ok(Json(json!({ "posts": posts })))
}
