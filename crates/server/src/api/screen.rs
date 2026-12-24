//! `/api/machines/{id}/screen/…`: the person's hands on the screen of a machine (FR-scr-15):
//! taking the screen pauses the Bots, 「交還給 Bot」 lets them go on; the live picture and the input are in `live`.

mod input;
pub(crate) mod live;
mod stream;
mod video;

use std::sync::Arc;

use anybot_screen::Backend;
use anybot_store::Machine;
use axum::extract::{Path, State};
use axum::routing::put;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/machines/{id}/screen/taken", put(take))
        .merge(live::routes())
        .merge(stream::routes())
        .merge(video::routes())
}

/// The machine `id`, or the error for a machine that is not there.
pub(super) async fn machine(state: &AppState, id: i64) -> Result<Machine, ApiError> {
    state
        .db()
        .get_machine(id)
        .await?
        .ok_or_else(|| ApiError::missing("not_found_machine"))
}

/// Which conversation's view of the screen: a Bot working on a desktop of its own is seen there.
#[derive(Deserialize, Default)]
pub(crate) struct Viewer {
    pub thread: Option<i64>,
    /// The page makes a line that broke again: nobody started to look just now.
    #[serde(default)]
    pub again: bool,
}

/// The desktop of its own the conversation `thread` used last on the host `m`: its video key and what to grab.
pub(crate) async fn desk_of(
    state: &AppState,
    m: &Machine,
    thread: Option<i64>,
) -> Option<(i64, Arc<dyn Backend>)> {
    if !m.is_host {
        return None;
    }
    state.screen().desks()?.for_thread(thread?).await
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
    set_taken(&state, id, body.taken).await?;
    Ok(Json(json!({ "taken": body.taken })))
}

/// Put the screen of the machine `id` into the person's hands, or back into the Bots'.
pub(super) async fn set_taken(state: &AppState, id: i64, taken: bool) -> Result<(), ApiError> {
    let was = state.screen_hold().is_taken(id);
    state.screen_hold().set_taken(id, taken);
    if was != taken {
        let thread = state.screen_hold().holder(id).map_or(0, |(_, t)| t);
        crate::api::live::taken(state, taken, thread, "screen", id).await?;
    }
    Ok(())
}

#[cfg(test)]
mod hand_tests;
#[cfg(test)]
pub(super) mod tests;
