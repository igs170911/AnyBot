//! What goes into the log: every API request (with its id) and every turn step (with its ids).

use std::time::Instant;

use anybot_store::Event;
use axum::extract::{Request, State};
use axum::http::HeaderValue;
use axum::middleware::Next;
use axum::response::Response;
use serde_json::Value;
use tokio::sync::broadcast;

use crate::state::AppState;

/// Events read from the database at a time.
const PAGE: u32 = 200;

/// Log each `/api` request as `request id=… METHOD /path status=… ms=…` (no query, no body) and
/// answer with the id as `x-request-id`.
pub(crate) async fn trace_requests(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let id = state.logs().next_id();
    let (method, path) = (req.method().clone(), req.uri().path().to_owned());
    let start = Instant::now();
    let mut res = next.run(req).await;
    if let Ok(v) = HeaderValue::from_str(&id) {
        res.headers_mut().insert("x-request-id", v);
    }
    if path.starts_with("/api/") {
        state.logs().line(&format!(
            "request id={id} {method} {path} status={} ms={}",
            res.status().as_u16(),
            start.elapsed().as_millis()
        ));
    }
    res
}

/// A word from the event's own body that is safe to log: short, letters, digits and `_-.:`.
fn word(body: &Value, key: &str) -> Option<String> {
    let s = body.get(key)?.as_str()?;
    let ok = s.len() <= 60
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-.:".contains(c));
    ok.then(|| s.to_owned())
}

/// The log line of a turn event, or none for the events that are not logged. Only ids, the
/// tool's name and the outcome are written: never text, arguments or results.
pub(crate) fn turn_line(e: &Event) -> Option<String> {
    let detail: &[&str] = match e.data.kind.as_str() {
        "turn.started" => &[],
        "turn.ended" => &["reason", "error_kind"],
        "tool.call" => &["name"],
        "tool.finished" => &["outcome"],
        _ => return None,
    };
    let body: Value = serde_json::from_str(&e.data.body).unwrap_or(Value::Null);
    let id = |v: Option<i64>| v.map_or_else(|| "-".to_owned(), |n| n.to_string());
    let mut line = format!(
        "turn thread={} turn={} step={} seq={} event={}",
        id(e.data.thread_id),
        id(e.data.turn_id),
        id(e.data.step),
        e.seq,
        e.data.kind
    );
    for k in detail {
        if let Some(w) = word(&body, k) {
            line.push_str(&format!(" {k}={w}"));
        }
    }
    Some(line)
}

/// Log the turns as they happen, from the event log, until the server stops.
pub(crate) async fn trace_turns(state: AppState) {
    let db = state.db().clone();
    let mut wake = db.subscribe();
    let stop = state.shutting_down();
    tokio::pin!(stop);
    let Ok(mut last) = db.tail_seq().await else {
        return;
    };
    state.logs().line("server started");
    loop {
        while let Ok(page) = db.read_since(last, PAGE).await {
            if page.is_empty() {
                break;
            }
            for e in &page {
                if let Some(line) = turn_line(e) {
                    state.logs().line(&line);
                }
                last = e.seq;
            }
        }
        tokio::select! {
            () = &mut stop => return,
            got = wake.recv() => {
                if matches!(got, Err(broadcast::error::RecvError::Closed)) {
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
