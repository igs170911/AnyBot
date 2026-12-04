//! `/api/machines/{id}/screen/…`: the person's hands on the screen of a machine (FR-scr-15):
//! 「我來操作」 pauses the Bots, 「交還給 Bot」 lets them go on; the live picture is in `live`.

mod live;

use anybot_store::{HOST_ID, Machine};
use axum::extract::{Path, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/machines/{id}/screen/taken", put(take))
        .route("/machines/{id}/screen/input", post(input))
        .route("/threads/{id}/screen", get(of_thread))
        .merge(live::routes())
}

/// The machine `id`, or the error for a machine that is not there.
async fn machine(state: &AppState, id: i64) -> Result<Machine, ApiError> {
    state
        .db()
        .get_machine(id)
        .await?
        .ok_or_else(|| ApiError::missing("not_found_machine"))
}

#[derive(Deserialize)]
struct Taken {
    taken: bool,
}

/// 「我來操作」 (`true`) makes every Bot that wants to act on this machine's screen wait; 「交還給 Bot」 (`false`) lets them go on.
async fn take(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<Taken>,
) -> Result<Json<Value>, ApiError> {
    machine(&state, id).await?;
    let was = state.screen_hold().is_taken(id);
    state.screen_hold().set_taken(id, body.taken);
    if was != body.taken {
        let kind = if body.taken {
            "screen.taken"
        } else {
            "screen.given_back"
        };
        let e = anybot_store::NewEvent::new(kind, "user", json!({ "machine": id }).to_string());
        state.db().append(e).await?;
    }
    Ok(Json(json!({ "taken": body.taken })))
}

/// What the person did in the live view of a machine's screen: a click, a turn of the wheel or a key,
/// in the picture they see. Only while they have the screen in their hands (FR-scr-15); this is the person,
/// so the gate is not asked, and the record says what kind of input it was (never the text).
async fn input(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let m = machine(&state, id).await?;
    if !state.screen_hold().is_taken(id) {
        return Err(ApiError::clash("screen_not_taken"));
    }
    if m.is_host {
        let backend = state.screen().backend();
        let frame = backend
            .live()
            .await
            .map_err(|_| ApiError::bad("screen_input"))?;
        let act = anybot_screen::input_act(&body, (frame.w, frame.h))
            .ok_or_else(|| ApiError::bad("screen_input"))?;
        backend
            .act(act)
            .await
            .map_err(|_| ApiError::bad("screen_input"))?;
    } else {
        state
            .hub()
            .screen_input(id, body.clone())
            .await
            .map_err(|_| ApiError::clash("screen_none"))?;
    }
    let kind = body["type"].as_str().unwrap_or_default();
    let note = json!({ "machine": id, "input": kind });
    let e = anybot_store::NewEvent::new("screen.input", "user", note.to_string());
    state.db().append(e).await?;
    Ok(Json(json!({ "ok": true })))
}

/// The machine whose screen this conversation has now, for 「打開即時畫面」 on a question card.
async fn of_thread(
    State(state): State<AppState>,
    Path(thread): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let Some(id) = state.screen_hold().held_by(thread) else {
        return Ok(Json(json!({ "machine": Value::Null })));
    };
    let m = machine(&state, id).await?;
    Ok(Json(json!({
        "machine": { "id": m.id, "name": m.name, "is_host": m.id == HOST_ID },
        "taken": state.screen_hold().is_taken(id),
    })))
}

#[cfg(test)]
mod tests;
