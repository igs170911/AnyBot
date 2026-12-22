//! `GET /api/machines/{id}/screen/video`: the video of a machine's screen on a WebSocket, for a page the WebRTC video
//! of `stream` cannot reach (a reverse proxy, an SSH tunnel, a firewall that lets only the page's own port through).
//!
//! Down: a binary message is one H.264 access unit behind one byte (1: a picture to start from). Up: the page
//! says it took one with a text message, so a slow line is given fewer pictures instead of later ones.

use std::time::{Duration, Instant};

use anybot_stream::{Au, Line, Pace, Turn, Viewer};
use axum::Router;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::response::Response;
use axum::routing::get;
use tokio::sync::broadcast::error::RecvError;

use crate::error::ApiError;
use crate::state::AppState;

/// How often the video starts afresh: a page can only let go of old pictures that no later one builds on.
const FRESH: Duration = Duration::from_secs(20);

pub fn routes() -> Router<AppState> {
    Router::new().route("/machines/{id}/screen/video", get(video))
}

async fn video(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(viewer): Query<super::Viewer>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let viewer = super::stream::join(&state, id, &viewer).await?;
    Ok(upgrade.on_upgrade(move |socket| serve(socket, viewer)))
}

fn message(au: &Au) -> Message {
    let mut out = Vec::with_capacity(1 + au.data.len());
    out.push(u8::from(au.key));
    out.extend_from_slice(&au.data);
    Message::Binary(out.into())
}

async fn serve(mut socket: WebSocket, mut viewer: Viewer) {
    let mut pace = Pace::default();
    let mut line = Line::new(Instant::now());
    let mut fresh = Instant::now();
    loop {
        tokio::select! {
            got = socket.recv() => match got {
                Some(Ok(Message::Text(_))) => {
                    let now = Instant::now();
                    if let Some(delay) = pace.taken(now) {
                        line.heard(delay, 0.0, now);
                        viewer.wants(line.step());
                    }
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                Some(Ok(_)) => {}
            },
            au = viewer.rx.recv() => match au {
                Ok(au) => match pace.next(au.key, Instant::now()) {
                    Turn::Send => {
                        if au.key {
                            fresh = Instant::now();
                            line.sent_key(fresh);
                        } else if fresh.elapsed() >= FRESH {
                            fresh = Instant::now();
                            viewer.want_key();
                        }
                        if socket.send(message(&au)).await.is_err() {
                            return;
                        }
                    }
                    Turn::SkipAndAsk => viewer.want_key(),
                    Turn::Skip => {
                        line.behind(Instant::now());
                        viewer.wants(line.step());
                    }
                },
                Err(RecvError::Lagged(_)) => pace.lost(),
                Err(RecvError::Closed) => return,
            },
        }
    }
}
