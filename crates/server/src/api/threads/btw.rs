//! `/api/threads/{id}/btw`: a question on the side, its answer streamed. Nothing of it is kept.

use std::convert::Infallible;

use anybot_agent::Exchange;
use anybot_provider::Event;
use axum::extract::{Path, State};
use axum::response::IntoResponse;
use axum::response::sse::{self, KeepAlive, Sse};
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::ReceiverStream;

use super::{MAX_TEXT, map};
use crate::error::ApiError;
use crate::state::AppState;

/// Most earlier questions that go along; the oldest are left out.
const MAX_EARLIER: usize = 8;

pub(super) fn routes() -> Router<AppState> {
    Router::new().route("/threads/{id}/btw", post(ask))
}

#[derive(Deserialize)]
struct Before {
    question: String,
    answer: String,
}

#[derive(Deserialize)]
struct AskBody {
    question: String,
    /// What was asked on the side before, oldest first: the page keeps it, the server does not.
    #[serde(default)]
    earlier: Vec<Before>,
}

/// Whether the text is there and not too long.
fn fits(text: &str) -> bool {
    !text.trim().is_empty() && text.chars().count() <= MAX_TEXT
}

fn frame(e: &Event) -> Result<sse::Event, Infallible> {
    Ok(sse::Event::default().data(serde_json::to_string(e).unwrap_or_default()))
}

async fn ask(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<AskBody>,
) -> Result<impl IntoResponse, ApiError> {
    let skip = body.earlier.len().saturating_sub(MAX_EARLIER);
    let earlier: Vec<Exchange> = body
        .earlier
        .into_iter()
        .skip(skip)
        .map(|b| Exchange {
            question: b.question,
            answer: b.answer,
        })
        .collect();
    // an answer may be longer than a message: it is the model's own
    if !fits(&body.question) || !earlier.iter().all(|e| fits(&e.question)) {
        return Err(ApiError::bad("message_bad"));
    }
    let answer = state
        .agent()
        .aside(id, &earlier, body.question.trim())
        .await
        .map_err(map)?;
    let frames = ReceiverStream::new(answer).map(|e| frame(&e));
    Ok(Sse::new(frames).keep_alive(KeepAlive::default()))
}

#[cfg(test)]
mod tests;
