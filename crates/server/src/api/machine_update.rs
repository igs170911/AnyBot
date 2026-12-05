//! `POST /api/machines/update`: the hands that are older than the host update
//! themselves to its version (FR-set-27), and how a machine stands with that.

use anybot_machine::Caps;
use anybot_store::Machine;
use anybot_update::{CURRENT, newer};
use axum::extract::State;
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::auth::session::log;
use crate::error::ApiError;
use crate::state::AppState;

#[cfg(test)]
mod tests;

pub fn routes() -> Router<AppState> {
    Router::new().route("/machines/update", post(update))
}

/// `older`: the hand runs a version before the host's; `can_update`: it can
/// update itself (hands from before #138 are updated by running the installer
/// there); `updating`: it was asked and has not said hello since.
pub(crate) fn update_state(state: &AppState, m: &Machine, caps: Option<&Caps>) -> Value {
    let older = !m.is_host && newer(CURRENT, &m.version);
    let can = older && caps.is_some_and(|c| c.updates);
    json!({
        "older": older,
        "can_update": can,
        "updating": state.hub().update_wanted(m.id),
    })
}

#[derive(Deserialize)]
struct Body {
    /// The machines to update; none means every hand that can.
    #[serde(default)]
    ids: Option<Vec<i64>>,
}

async fn update(
    State(state): State<AppState>,
    Json(body): Json<Body>,
) -> Result<Json<Value>, ApiError> {
    let all = state.db().list_machines().await?;
    let can: Vec<i64> = all
        .iter()
        .filter(|m| {
            update_state(&state, m, Caps::from_json(&m.caps_json).as_ref())["can_update"] == true
        })
        .map(|m| m.id)
        .collect();
    let ids = match body.ids {
        None => can,
        Some(ids) => {
            if ids.iter().any(|id| !can.contains(id)) {
                return Err(ApiError::clash("update_hand_cannot"));
            }
            ids
        }
    };
    if ids.is_empty() {
        return Err(ApiError::clash("update_hand_none"));
    }
    log(&state, "update.hands", json!({ "ids": ids })).await?;
    state.hub().want_update(&ids);
    for id in &ids {
        state.hub().changed(*id);
    }
    Ok(Json(json!({ "ids": ids })))
}
