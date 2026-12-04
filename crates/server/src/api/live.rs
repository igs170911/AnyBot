//! `GET /api/threads/{id}/live`: which picture is "the Bot's screen" in a conversation right now (the
//! browser tab or a machine's screen, whichever the Bot used last) and whether the person drives it.

use std::time::Instant;

use anybot_store::HOST_ID;
use axum::extract::{Path, State};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/threads/{id}/live", get(live))
}

/// Which tool the Bot used last: its tab (on a machine) or the screen of a machine.
#[derive(Debug, PartialEq, Eq)]
enum Pick {
    Browser(i64),
    Screen(i64),
    None,
}

/// The more recent of the two; the browser when both are equally recent.
fn pick(browser: Option<(i64, Instant)>, screen: Option<(i64, Instant)>) -> Pick {
    match (browser, screen) {
        (None, None) => Pick::None,
        (Some((m, _)), None) => Pick::Browser(m),
        (None, Some((m, _))) => Pick::Screen(m),
        (Some((b, at)), Some((m, s))) => {
            if s > at {
                Pick::Screen(m)
            } else {
                Pick::Browser(b)
            }
        }
    }
}

/// Where the Bot's tab for `thread` is (the host or a hand) and when it last used it.
pub(super) async fn tab_of(state: &AppState, thread: i64) -> Option<(i64, Instant)> {
    let host = state
        .browser()
        .live_used(thread)
        .await
        .map(|at| (HOST_ID, at));
    let hand = state.hub().tab_of(thread);
    match (host, hand) {
        (Some(h), Some(r)) => Some(if r.1 > h.1 { r } else { h }),
        (h, r) => h.or(r),
    }
}

async fn machine_json(state: &AppState, id: i64) -> Result<Value, ApiError> {
    let m = state.db().get_machine(id).await?;
    let name = m
        .map(|m| if m.alias.is_empty() { m.name } else { m.alias })
        .unwrap_or_default();
    Ok(json!({ "id": id, "name": name, "is_host": id == HOST_ID }))
}

/// Write that the person took (or gave back) a picture, for every open page to show.
pub(super) async fn taken(
    state: &AppState,
    taken: bool,
    thread: i64,
    kind: &str,
    machine: i64,
) -> Result<(), ApiError> {
    let name = if taken {
        "live.taken"
    } else {
        "live.given_back"
    };
    let body = json!({ "thread": thread, "kind": kind, "machine": machine });
    state
        .db()
        .append(anybot_store::NewEvent::new(name, "user", body.to_string()))
        .await?;
    Ok(())
}

/// The state of the Bot's tab and of its screen in a conversation, and which one it used last; the
/// page shows `current` first and may switch to the other when both are there.
async fn live(
    State(state): State<AppState>,
    Path(thread): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let tab = tab_of(&state, thread).await;
    let screen = state.screen_hold().held_since(thread);
    let current = match pick(tab, screen) {
        Pick::None => "none",
        Pick::Browser(_) => "browser",
        Pick::Screen(_) => "screen",
    };
    let browser = match tab {
        Some((m, _)) => Some(json!({
            "machine": machine_json(&state, m).await?,
            "taken": state.browser().is_taken(thread),
        })),
        None => None,
    };
    let screen = match screen {
        Some((m, _)) => Some(json!({
            "machine": machine_json(&state, m).await?,
            "taken": state.screen_hold().is_taken(m),
        })),
        None => None,
    };
    Ok(Json(
        json!({ "current": current, "browser": browser, "screen": screen }),
    ))
}

#[cfg(test)]
mod tests;
