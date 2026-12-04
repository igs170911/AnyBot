//! `/api/machines/{id}/screen/live`: the live view of a machine's screen on one WebSocket (FR-scr-14, FR-scr-15).
//!
//! Down: `state` (which screen it is, whether it is ready, who has it and whether the person drives it) as
//! text, and each picture as a binary JPEG (see `live_ws`). Up: the person's input. The host looks at its
//! screen only while the socket is open, as fast as the last picture can be sent (up to about fifteen a
//! second), and sends a picture only when it changed (NFR-scr-2); an input makes it look at once.

use std::sync::Arc;
use std::time::{Duration, Instant};

use anybot_machine::{Caps, Pace};
use anybot_screen::{Backend, Status};
use anybot_store::Machine;
use axum::Router;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{Path, State};
use axum::response::Response;
use axum::routing::get;
use serde_json::{Value, json};
use tokio::sync::{Notify, mpsc};

use crate::api::live_ws::{Down, down_of, frame, serve};
use crate::error::ApiError;
use crate::state::AppState;

/// How often the state of a screen is looked at again.
const STATE_EVERY: Duration = Duration::from_millis(500);

pub fn routes() -> Router<AppState> {
    Router::new().route("/machines/{id}/screen/live", get(live))
}

async fn live(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let m = super::machine(&state, id).await?;
    Ok(upgrade.on_upgrade(move |socket| {
        let input = state.clone();
        serve(
            socket,
            move |tx, poke| pump(state, m, tx, poke),
            move |body| {
                let state = input.clone();
                async move {
                    let _ = super::apply_input(&state, id, body).await;
                }
            },
        )
    }))
}

/// Whether the machine has a screen, and whether its screen tool works (FR-scr-24).
pub(crate) struct Readiness {
    pub screen: bool,
    pub ready: bool,
    pub code: String,
    pub params: Value,
}

pub(crate) async fn readiness(state: &AppState, m: &Machine) -> Readiness {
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

/// Look at the host's screen and send it when it changed since `last`; `None` when the viewer is gone, else whether it changed.
async fn host_frame(
    backend: &Arc<dyn Backend>,
    tx: &mpsc::Sender<Down>,
    last: &mut Option<u64>,
) -> Option<bool> {
    let Ok(shot) = backend.live().await else {
        return Some(false);
    };
    let Some(p) = anybot_screen::picture_unless(&shot, *last) else {
        return Some(false);
    };
    *last = Some(p.fingerprint);
    let size = (p.w, p.h, p.screen_w, p.screen_h);
    tx.send(frame(&p.image, size)).await.ok().map(|()| true)
}

/// The pictures of a hand's screen, passed on while the hand is ready and the page is there.
async fn hand_frames(
    state: &AppState,
    id: i64,
    watch: &mut Option<anybot_machine::LiveWatch>,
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
async fn tell(state: &AppState, id: i64, told: &mut Value, tx: &mpsc::Sender<Down>) -> bool {
    let now = state_now(state, id).await;
    if now != *told {
        if tx.send(Down::State(now.clone())).await.is_err() {
            return false;
        }
        *told = now;
    }
    true
}

/// Wait for a picture of the hand (or for the state to be looked at again); `false` when the page is gone.
async fn hand_wait(watch: &mut Option<anybot_machine::LiveWatch>, tx: &mpsc::Sender<Down>) -> bool {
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
    let down = got
        .and_then(|data| serde_json::from_str::<Value>(&data).ok())
        .and_then(|body| down_of("frame", &body));
    match down {
        Some(d) => tx.send(d).await.is_ok(),
        None => true,
    }
}

/// Look at the host's screen until the page is gone; the looks come as fast as the last picture went, and at once after an input.
async fn host_loop(state: &AppState, tx: &mpsc::Sender<Down>, poke: &Notify, id: i64) {
    let backend = state.screen().backend().clone();
    let (mut told, mut last, mut pace) = (Value::Null, None, Pace::default());
    let mut state_at: Option<Instant> = None;
    loop {
        let started = tokio::time::Instant::now();
        if state_at.is_none_or(|t| t.elapsed() >= STATE_EVERY) {
            if !tell(state, id, &mut told, tx).await {
                return;
            }
            state_at = Some(Instant::now());
        }
        let ready = told["ready"].as_bool().unwrap_or(false);
        let changed = if ready {
            match host_frame(&backend, tx, &mut last).await {
                Some(c) => c,
                None => return,
            }
        } else {
            false
        };
        pace.looked(changed);
        tokio::select! {
            () = tx.closed() => return,
            _ = pace.wait(started, poke) => {}
        }
    }
}

/// Send the state and the pictures of the screen of `m` until the page is gone.
pub(super) async fn pump(state: AppState, m: Machine, tx: mpsc::Sender<Down>, poke: Arc<Notify>) {
    if m.is_host {
        host_loop(&state, &tx, &poke, m.id).await;
        return;
    }
    let mut told = Value::Null;
    let mut watch: Option<anybot_machine::LiveWatch> = None;
    loop {
        if !tell(&state, m.id, &mut told, &tx).await {
            return;
        }
        let ready = told["ready"].as_bool().unwrap_or(false);
        hand_frames(&state, m.id, &mut watch, ready).await;
        if !hand_wait(&mut watch, &tx).await {
            return;
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod socket_tests;
