//! `/api/providers/{id}/try`: ask one question and stream the answer.

use std::convert::Infallible;
use std::time::Instant;

use anybot_provider::{Event, Request};
use anybot_store::{Db, NewEvent};
use axum::extract::{Path, State};
use axum::response::IntoResponse;
use axum::response::sse::{self, KeepAlive, Sse};
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;

use super::providers::{not_found, saved_client};
use crate::error::ApiError;
use crate::state::AppState;

/// Longest question accepted, in characters.
const MAX_TEXT: usize = 20_000;

pub fn routes() -> Router<AppState> {
    Router::new().route("/providers/{id}/try", post(try_it))
}

#[derive(Deserialize)]
struct TryBody {
    model: String,
    text: String,
}

/// What a finished call is logged with: counts and the error kind, never
/// the question, the answer or a key.
#[derive(Default)]
struct Tally {
    input: u64,
    output: u64,
    cache_read: u64,
    cache_write: u64,
    error_kind: Option<&'static str>,
    /// What the service said, with anything key-like hidden.
    error_message: Option<String>,
}

impl Tally {
    fn see(&mut self, e: &Event) {
        match e {
            Event::Usage {
                input,
                output,
                cache_read,
                cache_write,
            } => {
                (self.input, self.output) = (*input, *output);
                (self.cache_read, self.cache_write) = (*cache_read, *cache_write);
            }
            Event::Error { kind, message } => {
                self.error_kind = Some(kind.name());
                self.error_message = Some(anybot_provider::scrub(message));
            }
            _ => {}
        }
    }
}

async fn log_call(db: &Db, provider: i64, model: &str, started: Instant, t: Tally) {
    let body = json!({
        "provider_id": provider,
        "model": model,
        "input": t.input,
        "output": t.output,
        "cache_read": t.cache_read,
        "cache_write": t.cache_write,
        "duration_ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        "error_kind": t.error_kind,
        "error_message": t.error_message,
    });
    if let (Some(kind), Some(said)) = (t.error_kind, &t.error_message) {
        eprintln!("model call failed: service {provider} / {model} / {kind} / {said}");
    }
    if let Err(e) = db
        .append(NewEvent::new("model.call", "user", body.to_string()))
        .await
    {
        eprintln!("database error: {e}");
    }
}

fn frame(e: &Event) -> Result<sse::Event, Infallible> {
    Ok(sse::Event::default().data(serde_json::to_string(e).unwrap_or_default()))
}

async fn try_it(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<TryBody>,
) -> Result<impl IntoResponse, ApiError> {
    let model = body.model.trim().to_owned();
    if model.is_empty() || body.text.trim().is_empty() || body.text.chars().count() > MAX_TEXT {
        return Err(ApiError::bad("try_need"));
    }
    let p = state.db().get_provider(id).await?.ok_or_else(not_found)?;
    let (out, stream) = mpsc::channel(16);
    let db = state.db().clone();
    let started = Instant::now();
    let c = saved_client(&state, &p).await;
    tokio::spawn(async move {
        let mut tally = Tally::default();
        match c {
            Ok(c) => {
                let mut rx = c.chat(&Request::ask(model.clone(), body.text));
                while let Some(e) = rx.recv().await {
                    tally.see(&e);
                    if out.send(frame(&e)).await.is_err() {
                        break;
                    }
                }
            }
            Err(err) => {
                let e = Event::error(err);
                tally.see(&e);
                let _ = out.send(frame(&e)).await;
            }
        }
        log_call(&db, id, &model, started, tally).await;
    });
    Ok(Sse::new(ReceiverStream::new(stream)).keep_alive(KeepAlive::default()))
}

#[cfg(test)]
#[path = "try_it_tests.rs"]
mod tests;
