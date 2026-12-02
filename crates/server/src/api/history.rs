//! `/api/history`: what changed in a Bot or in the system settings, and putting a change back.

#[cfg(test)]
mod tests;

use anybot_store::{Change, Device, Error, change_json};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

const LIMIT: u32 = 200;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/history/bot/{id}", get(bot))
        .route("/history/system", get(system))
        .route("/history/{seq}/revert", post(revert))
}

fn map_error(e: Error) -> ApiError {
    match e {
        Error::NoSuchChange(_) => ApiError::missing("not_found_change"),
        Error::NoSuchBot(_) => ApiError::missing("not_found_bot"),
        other => other.into(),
    }
}

/// Models are shown as `service · model`, not as ids.
async fn view(state: &AppState, device: &Device, list: Vec<Change>) -> Value {
    let lang = crate::lang::of_device(state, &device.id).await;
    let mut out = Vec::new();
    for c in list {
        let (before, after) = if c.kind == "models" {
            let db = state.db();
            (
                json!(db.model_labels(&c.before).await),
                json!(db.model_labels(&c.after).await),
            )
        } else {
            (c.before.clone(), c.after.clone())
        };
        let mut v = change_json(&c, &before, &after);
        if let Some(def) = anybot_core::find(&c.key).filter(|_| c.kind == "setting") {
            v["label"] = json!(def.label(lang));
        }
        out.push(v);
    }
    json!({ "changes": out })
}

async fn bot(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    if state.db().get_bot(id).await.map_err(map_error)?.is_none() {
        return Err(ApiError::missing("not_found_bot"));
    }
    let list = state.db().bot_history(id, LIMIT).await.map_err(map_error)?;
    Ok(Json(view(&state, &device, list).await))
}

async fn system(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
) -> Result<Json<Value>, ApiError> {
    let list = state.db().system_history(LIMIT).await.map_err(map_error)?;
    Ok(Json(view(&state, &device, list).await))
}

#[derive(Deserialize)]
struct RevertQuery {
    /// Which field of a Bot change that held several.
    key: Option<String>,
}

async fn revert(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    Path(seq): Path<u64>,
    Query(q): Query<RevertQuery>,
) -> Result<Json<Value>, ApiError> {
    state
        .db()
        .revert_change(seq, q.key.as_deref(), &format!("device:{}", device.id))
        .await
        .map_err(map_error)?;
    Ok(Json(json!({ "ok": true })))
}
