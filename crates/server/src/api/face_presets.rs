//! `/api/face-presets`: 我的風格, the faces saved for reuse, the same on every device.

#[cfg(test)]
mod tests;

use anybot_core::Face;
use anybot_store::FacePreset;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

const MAX_NAME: usize = 40;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/face-presets", get(list).post(create))
        .route("/face-presets/{id}", delete(remove))
}

fn view(p: &FacePreset) -> Value {
    let face = serde_json::from_str(&p.face_json).unwrap_or(Value::Null);
    json!({ "id": p.id, "name": p.name, "face": face, "created_ms": p.created_ms })
}

async fn list(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let rows = state.db().list_face_presets().await?;
    let views: Vec<Value> = rows.iter().map(view).collect();
    Ok(Json(json!({ "presets": views })))
}

#[derive(Deserialize)]
struct NewPreset {
    name: String,
    face: Value,
}

async fn create(
    State(state): State<AppState>,
    Json(body): Json<NewPreset>,
) -> Result<Json<Value>, ApiError> {
    let name = body.name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME {
        return Err(ApiError::bad_request("名稱要 1 到 40 個字"));
    }
    let face = Face::from_json(&body.face).map_err(|e| ApiError::bad_request(e.to_string()))?;
    let row = state
        .db()
        .create_face_preset(name, &face.to_json().to_string())
        .await?;
    Ok(Json(view(&row)))
}

async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    if state.db().delete_face_preset(id).await? {
        Ok(Json(json!({ "ok": true })))
    } else {
        Err(ApiError::new(StatusCode::NOT_FOUND, "找不到這個風格"))
    }
}
