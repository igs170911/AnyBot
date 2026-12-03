//! `/api/threads/{id}/browser/live`: the live view of the Bot's tab as server-sent events (FR-br-13).
//!
//! `state` says whether a tab is open and what it shows; `frame` carries one JPEG (base64) and the
//! page size. Frames flow only while this stream is open: when the viewer leaves, the screencast stops.

use std::convert::Infallible;
use std::time::Duration;

use axum::Router;
use axum::extract::{Path, State};
use axum::response::IntoResponse;
use axum::response::sse::{self, KeepAlive, Sse};
use axum::routing::get;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;

use crate::state::AppState;

type Item = Result<sse::Event, Infallible>;

/// How long a quiet page may go without a frame before the loop looks at the tab again.
const WAIT: Duration = Duration::from_millis(800);
/// How long to wait before looking for a tab again when there is none.
const IDLE: Duration = Duration::from_secs(1);

pub fn routes() -> Router<AppState> {
    Router::new().route("/threads/{id}/browser/live", get(live))
}

fn event(name: &str, body: &Value) -> Item {
    Ok(sse::Event::default().event(name).data(body.to_string()))
}

async fn live(State(state): State<AppState>, Path(thread): Path<i64>) -> impl IntoResponse {
    let (tx, rx) = mpsc::channel(4);
    tokio::spawn(pump(state, thread, tx));
    Sse::new(ReceiverStream::new(rx)).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
}

/// What the tab shows now, for the `state` event.
async fn tab_state(state: &AppState, thread: i64, page: &anybot_browser::Page) -> Value {
    let (url, title) = page.url_title().await;
    let taken = state.browser().is_taken(thread);
    json!({ "live": true, "url": url, "title": title, "taken": taken })
}

/// Tell the viewer `now` if it differs from `last`; `false` when the viewer is gone.
async fn tell(tx: &mpsc::Sender<Item>, last: &mut Value, now: Value) -> bool {
    if *last == now {
        return true;
    }
    if tx.send(event("state", &now)).await.is_err() {
        return false;
    }
    *last = now;
    true
}

/// Send the frames of `page` until the thread's tab is another one; `false` when the viewer is gone.
async fn follow(
    state: &AppState,
    thread: i64,
    page: &anybot_browser::Page,
    tx: &mpsc::Sender<Item>,
    last: &mut Value,
) -> bool {
    let Ok(mut cast) = state.browser().watch(page).await else {
        tokio::time::sleep(IDLE).await;
        return true;
    };
    loop {
        if !tell(tx, last, tab_state(state, thread, page).await).await {
            return false;
        }
        let frame = tokio::select! {
            () = tx.closed() => return false,
            f = cast.next(WAIT) => f,
        };
        if let Some(f) = frame {
            let body = json!({ "data": f.data, "w": f.width, "h": f.height });
            if tx.send(event("frame", &body)).await.is_err() {
                return false;
            }
        }
        let current = state.browser().live_page(thread).await;
        if current.as_ref().map(|p| &p.tab) != Some(&page.tab) {
            return true;
        }
    }
}

async fn pump(state: AppState, thread: i64, tx: mpsc::Sender<Item>) {
    let mut last = Value::Null;
    loop {
        let Some(page) = state.browser().live_page(thread).await else {
            if !tell(&tx, &mut last, json!({ "live": false })).await {
                return;
            }
            tokio::select! {
                () = tx.closed() => return,
                () = tokio::time::sleep(IDLE) => continue,
            }
        };
        if !follow(&state, thread, &page, &tx, &mut last).await {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::vault_of;

    // FR-br-13
    #[tokio::test]
    async fn a_thread_without_a_tab_is_told_it_is_not_live_and_the_pump_ends_with_the_viewer() {
        let s = anybot_tools::test_support::setup("live-idle", 0).await;
        let state = AppState::new(s.db.clone(), vault_of(&s.db));
        let (tx, mut rx) = mpsc::channel(4);
        let task = tokio::spawn(pump(state, s.thread, tx));
        let first = rx.recv().await.expect("a state event").expect("infallible");
        let text = format!("{first:?}");
        assert!(text.contains("live") && text.contains("false"), "{text}");
        drop(rx);
        tokio::time::timeout(Duration::from_secs(5), task)
            .await
            .expect("the pump stops when nobody watches")
            .expect("no panic");
    }
}
