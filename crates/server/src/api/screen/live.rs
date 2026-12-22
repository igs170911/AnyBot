//! `/api/machines/{id}/screen/live`: the live view of a machine's screen on one WebSocket (FR-scr-14, FR-scr-15).
//!
//! Down: `state` (which screen it is, whether it is ready, who has it and whether the person drives it) as
//! text. Up: the person's input. The picture is not on this socket: it is the WebRTC video of `stream`.

use std::sync::Arc;
use std::time::Duration;

use anybot_machine::Caps;
use anybot_screen::Status;
use anybot_store::Machine;
use axum::Router;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{Path, Query, State};
use axum::response::Response;
use axum::routing::get;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::input::Driver;
use crate::api::live_ws::{Down, serve};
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
    Query(viewer): Query<super::Viewer>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let m = super::machine(&state, id).await?;
    Ok(upgrade.on_upgrade(move |socket| {
        let input = state.clone();
        let driver = Arc::new(Driver::new(state.db().clone(), id, viewer.thread));
        serve(
            socket,
            move |tx, _poke| pump(state, m, viewer.thread, tx),
            move |body| {
                let (state, driver) = (input.clone(), driver.clone());
                async move {
                    driver
                        .input(&state, &body)
                        .await
                        .map_err(|e| e.code().to_owned())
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
async fn state_now(state: &AppState, id: i64, thread: Option<i64>) -> Value {
    let Ok(Some(m)) = state.db().get_machine(id).await else {
        return json!({ "id": id, "screen": false });
    };
    let r = readiness(state, &m).await;
    let error_key = super::desk_of(state, &m, thread)
        .await
        .map_or(id, |(k, _)| k);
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
        "stream_error": state.video().error(error_key),
    })
}

/// Tell the page the state when it changed; `false` when the page is gone.
async fn tell(
    state: &AppState,
    id: i64,
    thread: Option<i64>,
    told: &mut Value,
    tx: &mpsc::Sender<Down>,
) -> bool {
    let now = state_now(state, id, thread).await;
    if now != *told {
        if tx.send(Down::State(now.clone())).await.is_err() {
            return false;
        }
        *told = now;
    }
    true
}

/// Send the state of the screen of `m` whenever it changes, until the page is gone. The picture does not come
/// over this socket: it is the WebRTC video of `stream`.
pub(super) async fn pump(state: AppState, m: Machine, thread: Option<i64>, tx: mpsc::Sender<Down>) {
    let mut told = Value::Null;
    loop {
        if !tell(&state, m.id, thread, &mut told, &tx).await {
            return;
        }
        if m.is_host {
            // somebody is looking: a desktop that was started again, or only now, is opened (INV-live-4)
            state.screen().backend().revive().await;
        }
        tokio::select! {
            () = tx.closed() => return,
            () = tokio::time::sleep(STATE_EVERY) => {}
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod socket_tests;
