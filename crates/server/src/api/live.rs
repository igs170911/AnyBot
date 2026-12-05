//! `GET /api/threads/{id}/live`: which picture is "the Bot's screen" in a conversation right now (the
//! browser tab or a machine's screen, whichever the Bot used last) and whether the person drives it.

use anybot_store::{HOST_ID, parse_machine_ref};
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

/// The later of the two calls (the seq of the event says which); the browser when there is no screen call.
fn pick(browser: Option<(i64, u64)>, screen: Option<(i64, u64)>) -> Pick {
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

/// The machine and the seq of the Bot's newest `browser` and `computer` calls in a conversation, read from its events.
pub(super) struct Pictures {
    pub browser: Option<(i64, u64)>,
    pub screen: Option<(i64, u64)>,
}

/// What the Bot last did in a conversation with its browser and with the screen (it stays true after the turn ended).
pub(super) async fn pictures(state: &AppState, thread: i64) -> Result<Pictures, ApiError> {
    let calls = state
        .db()
        .last_calls(thread, &["browser", "computer"])
        .await?;
    let mut out = Pictures {
        browser: None,
        screen: None,
    };
    for call in calls {
        let named = serde_json::from_str::<Value>(&call.args)
            .ok()
            .and_then(|a| a["machine"].as_str().and_then(parse_machine_ref));
        let machine = match named {
            Some(m) => m,
            None => match state.db().get_thread(thread).await? {
                Some(t) => state.db().machine_of_thread(thread, t.bot_id).await?,
                None => HOST_ID,
            },
        };
        let seen = Some((machine, call.seq));
        if call.name == "browser" {
            out.browser = seen;
        } else {
            out.screen = seen;
        }
    }
    Ok(out)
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
    let seen = pictures(&state, thread).await?;
    let current = match pick(seen.browser, seen.screen) {
        Pick::None => "none",
        Pick::Browser(_) => "browser",
        Pick::Screen(_) => "screen",
    };
    let browser = match seen.browser {
        Some((m, _)) => Some(json!({
            "machine": machine_json(&state, m).await?,
            "taken": state.browser().is_taken(thread),
            // 「在我的電腦上開這頁，我自己登入」 (#550): offered, and open now
            "desktop": crate::api::browser::can_open(&state, thread).await,
            "own_window": state.browser().person_window(thread),
        })),
        None => None,
    };
    let screen = match seen.screen {
        Some((m, _)) => Some(json!({
            "machine": machine_json(&state, m).await?,
            "taken": state.screen_hold().is_taken(m),
        })),
        None => None,
    };
    let used = seen.screen.map(|(m, _)| m);
    let sources = sources::sources(&state, thread, seen.browser.is_some(), used).await?;
    Ok(Json(
        json!({ "current": current, "browser": browser, "screen": screen, "sources": sources }),
    ))
}

mod sources;
#[cfg(test)]
mod tests;
