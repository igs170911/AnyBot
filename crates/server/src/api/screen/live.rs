//! `/api/machines/{id}/screen/live`: the live view of a machine's screen as server-sent events (FR-scr-14).
//!
//! `state` says which screen it is, whether it is ready, who has it and whether the person drives it;
//! `frame` carries one PNG (base64) with its size and the screen's. The host looks at its screen only
//! while this stream is open, about three times a second, and sends a frame only when the picture changed
//! (NFR-scr-2).

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use anybot_machine::Caps;
use anybot_screen::{Backend, Status};
use anybot_store::Machine;
use axum::Router;
use axum::extract::{Path, State};
use axum::response::IntoResponse;
use axum::response::sse::{self, KeepAlive, Sse};
use axum::routing::get;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;

use crate::error::ApiError;
use crate::state::AppState;

type Item = Result<sse::Event, Infallible>;

/// How often the host looks at its own screen while somebody watches.
const EVERY: Duration = anybot_machine::LIVE_EVERY;
/// How often the state of a hand's screen is looked at again when no picture came.
const STATE_EVERY: Duration = Duration::from_millis(500);

pub fn routes() -> Router<AppState> {
    Router::new().route("/machines/{id}/screen/live", get(live))
}

fn event(name: &str, body: &Value) -> Item {
    Ok(sse::Event::default().event(name).data(body.to_string()))
}

async fn live(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<impl IntoResponse, ApiError> {
    let m = super::machine(&state, id).await?;
    let (tx, rx) = mpsc::channel(4);
    tokio::spawn(pump(state, m, tx));
    Ok(Sse::new(ReceiverStream::new(rx))
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(15))))
}

/// Whether the machine has a screen, and whether its screen tool works (FR-scr-24).
struct Readiness {
    screen: bool,
    ready: bool,
    code: String,
    params: Value,
}

async fn readiness(state: &AppState, m: &Machine) -> Readiness {
    let none = Readiness {
        screen: false,
        ready: false,
        code: String::new(),
        params: Value::Null,
    };
    if m.is_host {
        return match state.screen().backend().peek().await {
            Status::Ready => Readiness {
                screen: true,
                ready: true,
                ..none
            },
            Status::NotReady(n) if n.code == "no_desktop" => none,
            Status::NotReady(n) => Readiness {
                screen: true,
                ready: false,
                code: n.code,
                params: n.params,
            },
        };
    }
    let Some(caps) = Caps::from_json(&m.caps_json).filter(|c| c.screen) else {
        return none;
    };
    match caps.screen_state {
        Some(s) => Readiness {
            screen: true,
            ready: s.ready && state.hub().is_online(m.id),
            code: s.code,
            params: s.params,
        },
        None => Readiness {
            screen: true,
            ready: state.hub().is_online(m.id),
            ..none
        },
    }
}

/// The `state` event now.
async fn state_now(state: &AppState, id: i64) -> Value {
    let Ok(Some(m)) = state.db().get_machine(id).await else {
        return json!({ "id": id, "screen": false });
    };
    let r = readiness(state, &m).await;
    let holder = match state.screen_hold().holder(id) {
        Some((bot, thread)) => {
            let name = match state.db().get_bot(bot).await {
                Ok(Some(b)) => b.name,
                _ => bot.to_string(),
            };
            json!({ "bot": bot, "thread": thread, "name": name })
        }
        None => Value::Null,
    };
    json!({
        "id": id,
        "machine": m.name,
        "is_host": m.is_host,
        "online": m.is_host || state.hub().is_online(id),
        "screen": r.screen,
        "ready": r.ready,
        "code": r.code,
        "params": r.params,
        "holder": holder,
        "taken": state.screen_hold().is_taken(id),
    })
}

/// One frame of the host's screen as the `frame` event, with the number that tells whether it changed.
fn frame_event(frame: &anybot_screen::Frame) -> (u64, Item) {
    let p = anybot_screen::picture(frame);
    (
        p.fingerprint,
        event("frame", &crate::screen_here::frame_body(&p)),
    )
}

/// Look at the host's screen and send what changed since `last`; `false` when the viewer is gone.
async fn host_frame(
    backend: &Arc<dyn Backend>,
    tx: &mpsc::Sender<Item>,
    last: &mut Option<u64>,
) -> bool {
    let Ok(frame) = backend.live().await else {
        return true;
    };
    if *last == Some(frame.fingerprint()) {
        return true;
    }
    let (fingerprint, item) = frame_event(&frame);
    *last = Some(fingerprint);
    tx.send(item).await.is_ok()
}

/// The pictures of a hand's screen, passed on while the hand is ready and the page is there.
async fn hand_frames(
    state: &AppState,
    id: i64,
    watch: &mut Option<anybot_machine::ScreenWatch>,
    ready: bool,
) {
    if !ready {
        *watch = None;
        return;
    }
    let current = watch
        .as_ref()
        .is_some_and(|w| state.hub().watching_current(id, w));
    if !current {
        *watch = state.hub().watch(id).await.ok();
    }
}

/// Tell the page the state when it changed; `false` when the page is gone.
async fn tell(state: &AppState, id: i64, told: &mut Value, tx: &mpsc::Sender<Item>) -> bool {
    let now = state_now(state, id).await;
    if now != *told {
        if tx.send(event("state", &now)).await.is_err() {
            return false;
        }
        *told = now;
    }
    true
}

/// Wait for a picture of the hand (or for the state to be looked at again); `false` when the page is gone.
async fn hand_wait(
    watch: &mut Option<anybot_machine::ScreenWatch>,
    tx: &mpsc::Sender<Item>,
) -> bool {
    let got = match watch.as_mut() {
        Some(w) => tokio::select! {
            () = tx.closed() => return false,
            data = w.next() => data,
            () = tokio::time::sleep(STATE_EVERY) => None,
        },
        None => tokio::select! {
            () = tx.closed() => return false,
            () = tokio::time::sleep(STATE_EVERY) => None,
        },
    };
    match got {
        Some(data) => tx
            .send(Ok(sse::Event::default().event("frame").data(data)))
            .await
            .is_ok(),
        None => true,
    }
}

async fn pump(state: AppState, m: Machine, tx: mpsc::Sender<Item>) {
    let mut told = Value::Null;
    let mut last: Option<u64> = None;
    let mut watch: Option<anybot_machine::ScreenWatch> = None;
    loop {
        if !tell(&state, m.id, &mut told, &tx).await {
            return;
        }
        let ready = told["ready"].as_bool().unwrap_or(false);
        let go_on = if m.is_host {
            let backend = state.screen().backend().clone();
            let seen = !ready || host_frame(&backend, &tx, &mut last).await;
            seen && wait_a_while(&tx).await
        } else {
            hand_frames(&state, m.id, &mut watch, ready).await;
            hand_wait(&mut watch, &tx).await
        };
        if !go_on {
            return;
        }
    }
}

/// Wait until the next look at the host's screen; `false` when the page is gone.
async fn wait_a_while(tx: &mpsc::Sender<Item>) -> bool {
    tokio::select! {
        () = tx.closed() => false,
        () = tokio::time::sleep(EVERY) => true,
    }
}

#[cfg(test)]
mod tests;
