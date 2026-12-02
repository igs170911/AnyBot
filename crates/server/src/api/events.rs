//! `/api/events` (server-sent events) and `/api/test-event`.

#[cfg(test)]
mod tests;

use std::convert::Infallible;
use std::time::Duration;

use anybot_store::Device;
use anybot_store::{Event, NewEvent};
use axum::Extension;
use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use axum::response::sse::{self, KeepAlive, Sse};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::{broadcast, mpsc};
use tokio_stream::wrappers::ReceiverStream;

use crate::error::ApiError;
use crate::state::AppState;

/// Events read from the database at a time.
const PAGE: u32 = 200;
/// Events waiting for a slow client before the sender pauses.
const QUEUE: usize = 16;
const KEEP_ALIVE: Duration = Duration::from_secs(15);

type Item = Result<sse::Event, Infallible>;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/events", get(stream))
        .route("/events/tail", get(tail))
        .route("/test-event", post(test_event))
}

#[derive(Deserialize)]
struct StreamQuery {
    since: Option<u64>,
}

#[derive(Deserialize)]
struct TestEventBody {
    client_id: String,
    text: String,
}

/// The JSON form of an event, as sent to clients.
pub fn event_json(e: &Event) -> Value {
    // a step's whole prompt can be large and the screen never shows it
    let body = if e.data.kind == "step.prompt" {
        json!({ "omitted": true })
    } else {
        serde_json::from_str(&e.data.body).unwrap_or(Value::String(e.data.body.clone()))
    };
    json!({
        "seq": e.seq,
        "at_ms": e.at_ms,
        "bot_id": e.data.bot_id,
        "thread_id": e.data.thread_id,
        "turn_id": e.data.turn_id,
        "step": e.data.step,
        "kind": e.data.kind,
        "actor": e.data.actor,
        "body": body,
        "v": e.data.v,
        "client_id": e.data.client_id,
    })
}

fn to_sse(e: &Event) -> sse::Event {
    sse::Event::default()
        .id(e.seq.to_string())
        .data(event_json(e).to_string())
}

async fn stream(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    headers: HeaderMap,
    Query(q): Query<StreamQuery>,
) -> impl IntoResponse {
    let from_header = headers
        .get("last-event-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse().ok());
    let start = from_header.or(q.since).unwrap_or(0);
    let (tx, rx) = mpsc::channel(QUEUE);
    let revoked = state.revocations();
    tokio::spawn(pump(state, device.id, revoked, start, tx));
    Sse::new(ReceiverStream::new(rx)).keep_alive(KeepAlive::new().interval(KEEP_ALIVE))
}

/// Send every event after `last`: first what is stored, then what arrives.
/// Always reading back from the database by seq means a lagging broadcast
/// receiver can neither skip nor repeat an event.
async fn pump(
    state: AppState,
    device_id: String,
    mut revoked: broadcast::Receiver<String>,
    mut last: u64,
    tx: mpsc::Sender<Item>,
) {
    // Subscribe before reading so nothing appended in between is missed.
    let mut wake = state.db().subscribe();
    let stop = state.shutting_down();
    tokio::pin!(stop);
    loop {
        loop {
            let Ok(page) = state.db().read_since(last, PAGE).await else {
                return;
            };
            if page.is_empty() {
                break;
            }
            for e in page {
                if tx.send(Ok(to_sse(&e))).await.is_err() {
                    return;
                }
                last = e.seq;
            }
        }
        loop {
            tokio::select! {
                () = &mut stop => return,
                () = tx.closed() => return,
                gone = revoked.recv() => match gone {
                    Ok(id) if id != device_id => {}
                    // Revoked, or too many revocations to tell: close; a
                    // reconnect is checked against the database again.
                    _ => return,
                },
                got = wake.recv() => match got {
                    Ok(seq) if seq <= last => {}
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => break,
                    Err(broadcast::error::RecvError::Closed) => return,
                },
            }
        }
    }
}

/// The seq of the newest event: a fresh page starts its stream here.
async fn tail(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    Ok(Json(json!({ "seq": state.db().tail_seq().await? })))
}

async fn test_event(
    State(state): State<AppState>,
    Json(body): Json<TestEventBody>,
) -> Result<Json<Value>, ApiError> {
    if body.client_id.trim().is_empty() {
        return Err(ApiError::bad_request("client_id 不能是空的"));
    }
    let mut event = NewEvent::new("test", "you", json!({ "text": body.text }).to_string());
    event.client_id = Some(body.client_id);
    let seq = state.db().append(event).await?;
    Ok(Json(json!({ "seq": seq })))
}
