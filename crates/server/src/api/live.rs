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

/// Which tool the Bot used last: its tab (`browser`) or the screen of a machine (`screen`).
#[derive(Debug, PartialEq, Eq)]
enum Pick {
    Browser,
    Screen(i64),
    None,
}

/// The more recent of the two; the browser when both are equally recent.
fn pick(browser: Option<Instant>, screen: Option<(i64, Instant)>) -> Pick {
    match (browser, screen) {
        (None, None) => Pick::None,
        (Some(_), None) => Pick::Browser,
        (None, Some((m, _))) => Pick::Screen(m),
        (Some(b), Some((m, s))) => {
            if s > b {
                Pick::Screen(m)
            } else {
                Pick::Browser
            }
        }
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

async fn live(
    State(state): State<AppState>,
    Path(thread): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let browser = state.browser().live_used(thread).await;
    let screen = state.screen_hold().held_since(thread);
    Ok(Json(match pick(browser, screen) {
        Pick::None => json!({ "kind": "none", "machine": Value::Null, "taken": false }),
        Pick::Browser => json!({
            "kind": "browser",
            "machine": machine_json(&state, HOST_ID).await?,
            "taken": state.browser().is_taken(thread),
        }),
        Pick::Screen(id) => json!({
            "kind": "screen",
            "machine": machine_json(&state, id).await?,
            "taken": state.screen_hold().is_taken(id),
        }),
    }))
}

#[cfg(test)]
mod tests;
