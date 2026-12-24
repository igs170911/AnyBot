//! `/api/threads/{id}/show`: the person shows the Bot a job once in the live view, and it becomes the draft of a
//! skill. What they do is written down in `crate::shows`; the draft waits for their yes like any other.

use std::sync::Arc;

use anybot_screen::Lookout;
use anybot_skills::pending;
use anybot_skills::show::{Nothing, Step, draft};
use anybot_store::HOST_ID;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{browser, screen};
use crate::error::ApiError;
use crate::shows::On;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/threads/{id}/show", get(now).put(start).delete(stop))
        .route("/threads/{id}/show/learn", post(learn))
}

#[derive(Deserialize)]
struct Start {
    /// The machine whose screen it is shown on; without one, the Bot's browser.
    machine: Option<i64>,
}

/// Take the picture over and write down what is done in it from now on.
async fn start(
    State(state): State<AppState>,
    Path(thread): Path<i64>,
    Json(body): Json<Start>,
) -> Result<Json<Value>, ApiError> {
    let on = match body.machine {
        None => {
            let at = browser::browser_machine(&state, thread).await;
            here(at.unwrap_or(HOST_ID))?;
            browser::hold(&state, thread).await?;
            On::Browser
        }
        Some(id) => {
            let m = screen::machine(&state, id).await?;
            here(id)?;
            screen::set_taken(&state, id, true).await?;
            let desk = screen::desk_of(&state, &m, Some(thread)).await;
            let screen = desk.map_or_else(|| state.screen().backend().clone(), |(_, d)| d);
            On::Screen(Arc::new(Lookout::new(screen)))
        }
    };
    state.shows().start(thread, on);
    now(State(state), Path(thread)).await
}

/// Only what happens on this computer can be looked at while it is done.
fn here(machine: i64) -> Result<(), ApiError> {
    if machine == HOST_ID {
        Ok(())
    } else {
        Err(ApiError::clash("show_host_only"))
    }
}

/// What is written down so far.
async fn now(
    State(state): State<AppState>,
    Path(thread): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let shown = state.shows().of(&state, thread).await;
    let (steps, full) = shown.as_ref().map_or((&[][..], false), |(s, f)| (s, *f));
    let steps: Vec<Value> = steps.iter().map(Step::to_json).collect();
    Ok(Json(
        json!({ "on": shown.is_some(), "steps": steps, "full": full }),
    ))
}

/// Forget it.
async fn stop(State(state): State<AppState>, Path(thread): Path<i64>) -> Json<Value> {
    state.shows().drop_of(thread);
    Json(json!({ "on": false, "steps": [], "full": false }))
}

#[derive(Deserialize)]
struct Learn {
    /// What was shown, in the person's words.
    goal: String,
    /// Which steps to use, by their place in the list.
    keep: Vec<usize>,
}

/// Have the Bot's model write the steps as a skill: the card of the draft. The showing is kept until that worked.
async fn learn(
    State(state): State<AppState>,
    Path(thread): Path<i64>,
    Json(body): Json<Learn>,
) -> Result<Json<Value>, ApiError> {
    let th = state.db().get_thread(thread).await?;
    let bot = th
        .ok_or_else(|| ApiError::missing("not_found_thread"))?
        .bot_id;
    let shown = state.shows().of(&state, thread).await;
    let (steps, _) = shown.ok_or_else(|| ApiError::missing("show_gone"))?;
    let steps: Vec<Step> = body
        .keep
        .iter()
        .filter_map(|i| steps.get(*i).cloned())
        .collect();
    if steps.is_empty() {
        return Err(ApiError::bad("show_empty"));
    }
    let ask = state.agent().asker();
    let id = match draft(state.db(), &ask, bot, body.goal.trim(), &steps).await {
        Ok(Ok(id)) => id,
        Ok(Err(Nothing::NoModel(why))) => {
            return Err(
                ApiError::coded(StatusCode::BAD_GATEWAY, "show_no_model").with(&[("why", &why)])
            );
        }
        Ok(Err(Nothing::NoDraft)) | Err(_) => {
            return Err(ApiError::coded(StatusCode::BAD_GATEWAY, "show_no_draft"));
        }
    };
    let card = pending::card(state.db(), id).await.ok().flatten();
    let card = card.ok_or_else(ApiError::internal)?;
    state.shows().drop_of(thread);
    Ok(Json(card.to_json()))
}

#[cfg(test)]
mod tests;
