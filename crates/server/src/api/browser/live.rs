//! `/api/threads/{id}/browser/live`: the live view of the Bot's tab on one WebSocket (FR-br-13, FR-br-14).
//!
//! Down: `state` (whether a tab is open and what it shows) as text, each picture as a binary JPEG with the
//! page size (see `live_ws`). Up: the person's input. Frames flow only while the socket is open: when the
//! viewer leaves, the screencast stops. The tab is on the host, or on a hand (its frames come over the
//! hand's line, FR-mach-8).

use std::sync::Arc;
use std::time::{Duration, Instant};

use anybot_machine::LiveWatch;
use anybot_store::HOST_ID;
use axum::Router;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{Path, State};
use axum::response::Response;
use axum::routing::get;
use serde_json::Value;
use tokio::sync::{Mutex, mpsc};

use crate::api::live::pictures;
use crate::api::live_ws::{Down, down_of, serve};
use crate::state::AppState;

/// How often the page looks again where the tab is, and tells a change of who drives it.
const EVERY: Duration = Duration::from_millis(500);

pub fn routes() -> Router<AppState> {
    Router::new().route("/threads/{id}/browser/live", get(live))
}

async fn live(
    State(state): State<AppState>,
    Path(thread): Path<i64>,
    upgrade: WebSocketUpgrade,
) -> Response {
    upgrade.on_upgrade(move |socket| {
        let place = Place::new(state.clone(), thread);
        serve(
            socket,
            move |tx, _poke| pump(state, thread, tx),
            move |body| {
                let place = place.clone();
                async move {
                    let machine = place.machine().await;
                    super::control::apply_on(&place.state, thread, machine, body)
                        .await
                        .map_err(|e| e.code().to_owned())
                }
            },
        )
    })
}

/// Where the tab of one live view is, looked up at most every `EVERY`: the person's inputs come many a
/// second, and finding the machine reads the whole conversation's calls (#545).
/// When the machine was last looked up, and what it was.
type Seen = Option<(Instant, Option<i64>)>;

#[derive(Clone)]
struct Place {
    state: AppState,
    thread: i64,
    seen: Arc<Mutex<Seen>>,
}

impl Place {
    fn new(state: AppState, thread: i64) -> Self {
        Self {
            state,
            thread,
            seen: Arc::new(Mutex::new(None)),
        }
    }

    async fn machine(&self) -> Option<i64> {
        let mut seen = self.seen.lock().await;
        if let Some((at, m)) = *seen
            && at.elapsed() < EVERY
        {
            return m;
        }
        let m = browser_machine(&self.state, self.thread).await;
        *seen = Some((Instant::now(), m));
        m
    }
}

/// The tab is on the host: its events until the tab moves to a hand; `false` when the viewer is gone.
async fn on_host(state: &AppState, thread: i64, tx: &mpsc::Sender<Down>) -> bool {
    let (events, mut seen) = mpsc::channel(4);
    let follow = state.browser().follow(thread, events);
    tokio::pin!(follow);
    let mut tick = tokio::time::interval(EVERY);
    loop {
        tokio::select! {
            () = &mut follow => return true,
            () = tx.closed() => return false,
            Some((name, body)) = seen.recv() => {
                if let Some(d) = down_of(name, &body) && tx.send(d).await.is_err() {
                    return false;
                }
            }
            _ = tick.tick() => {
                if browser_machine(state, thread).await.is_some_and(|m| m != HOST_ID) {
                    return true;
                }
            }
        }
    }
}

/// Where the browser of the conversation is: here while the person holds it, else the machine of the Bot's newest
/// `browser` call; `None` when it never used one.
pub(in crate::api) async fn browser_machine(state: &AppState, thread: i64) -> Option<i64> {
    if state.browser().is_held(thread) {
        return Some(HOST_ID);
    }
    let seen = pictures(state, thread).await.ok()?;
    seen.browser.map(|(m, _)| m)
}

/// What a hand sent about its tab: `{"event": "state" | "frame", "body": …}`.
fn parse(data: &str) -> Option<(String, Value)> {
    let mut v: Value = serde_json::from_str(data).ok()?;
    let name = v["event"].as_str()?.to_owned();
    Some((name, v["body"].take()))
}

/// The tab is on the hand `hand`: its events, with who drives it as the host knows it; `false` when the viewer is gone.
async fn on_hand(state: &AppState, hand: i64, thread: i64, tx: &mpsc::Sender<Down>) -> bool {
    let Ok(mut watch) = state.hub().watch_tab(hand, thread).await else {
        return tokio::time::timeout(EVERY, tx.closed()).await.is_err();
    };
    let (mut last, mut told) = (Value::Null, Value::Null);
    loop {
        if !hand_event(&mut watch, tx, &mut last).await {
            return false;
        }
        if last.is_object() {
            let mut now = last.clone();
            now["taken"] = state.browser().is_taken(thread).into();
            now["away"] = true.into();
            if now != told {
                if tx.send(Down::State(now.clone())).await.is_err() {
                    return false;
                }
                told = now;
            }
        }
        let here = browser_machine(state, thread).await;
        if here != Some(hand) || !state.hub().watching_current(hand, &watch) {
            return true;
        }
    }
}

/// Wait a while for what the hand sends; a frame goes on to the viewer, a state is kept in `last`. `false` when the viewer is gone.
async fn hand_event(watch: &mut LiveWatch, tx: &mpsc::Sender<Down>, last: &mut Value) -> bool {
    let got = tokio::select! {
        () = tx.closed() => return false,
        data = watch.next() => data,
        () = tokio::time::sleep(EVERY) => return true,
    };
    let Some((name, body)) = got.as_deref().and_then(parse) else {
        return true;
    };
    if name == "state" {
        *last = body;
        return true;
    }
    match down_of(&name, &body) {
        Some(d) => tx.send(d).await.is_ok(),
        None => true,
    }
}

async fn pump(state: AppState, thread: i64, tx: mpsc::Sender<Down>) {
    loop {
        let hand = browser_machine(&state, thread)
            .await
            .filter(|m| *m != HOST_ID);
        let go_on = match hand {
            Some(hand) => on_hand(&state, hand, thread, &tx).await,
            None => on_host(&state, thread, &tx).await,
        };
        if !go_on {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::vault_of;

    #[test]
    fn what_a_hand_sends_is_read_as_an_event_and_a_body() {
        let got = parse(r#"{"event":"frame","body":{"w":1}}"#);
        assert_eq!(got, Some(("frame".to_owned(), serde_json::json!({"w": 1}))));
        assert_eq!(parse("nope"), None);
        assert_eq!(parse(r#"{"body":1}"#), None);
    }

    // FR-br-13
    #[tokio::test]
    async fn a_thread_without_a_tab_is_told_it_is_not_live_and_the_pump_ends_with_the_viewer() {
        let s = anybot_tools::test_support::setup("live-idle", 0).await;
        let state = AppState::new(s.db.clone(), vault_of(&s.db));
        let (tx, mut rx) = mpsc::channel(4);
        let task = tokio::spawn(pump(state, s.thread, tx));
        let first = rx.recv().await.expect("a state event");
        let text = format!("{first:?}");
        assert!(text.contains("live") && text.contains("false"), "{text}");
        drop(rx);
        tokio::time::timeout(Duration::from_secs(5), task)
            .await
            .expect("the pump stops when nobody watches")
            .expect("no panic");
    }
}
