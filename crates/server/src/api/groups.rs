//! `/api/groups`: the rail sections that Bots are sorted into.

#[cfg(test)]
mod tests;

use anybot_store::{Error, Group};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/groups", get(list).post(create))
        .route("/groups/{id}", axum::routing::put(update).delete(remove))
}

fn not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "找不到這個分區")
}

fn map_error(e: Error) -> ApiError {
    match e {
        Error::GroupNameTaken => ApiError::conflict(e.to_string()),
        Error::BadGroupName => ApiError::bad_request(e.to_string()),
        other => other.into(),
    }
}

fn view(g: &Group) -> Value {
    json!({ "id": g.id, "name": g.name, "sort": g.sort })
}

async fn list(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let groups = state.db().list_groups().await.map_err(map_error)?;
    let views: Vec<Value> = groups.iter().map(view).collect();
    Ok(Json(json!({ "groups": views })))
}

#[derive(Deserialize)]
struct NameBody {
    name: String,
}

async fn create(
    State(state): State<AppState>,
    Json(body): Json<NameBody>,
) -> Result<Json<Value>, ApiError> {
    let g = state
        .db()
        .create_group(&body.name)
        .await
        .map_err(map_error)?;
    Ok(Json(view(&g)))
}

#[derive(Deserialize)]
struct UpdateBody {
    name: Option<String>,
    #[serde(rename = "move")]
    direction: Option<String>,
}

async fn update(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<UpdateBody>,
) -> Result<Json<Value>, ApiError> {
    match (body.name, body.direction.as_deref()) {
        (Some(name), None) => {
            let g = state.db().rename_group(id, &name).await;
            let g = g.map_err(map_error)?.ok_or_else(not_found)?;
            Ok(Json(view(&g)))
        }
        (None, Some(dir @ ("up" | "down"))) => {
            let found = state.db().move_group(id, dir == "up").await;
            if !found.map_err(map_error)? {
                return Err(not_found());
            }
            list(State(state)).await
        }
        _ => Err(ApiError::bad_request("要給 name，或 move 為 up／down")),
    }
}

async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    if !state.db().delete_group(id).await.map_err(map_error)? {
        return Err(not_found());
    }
    Ok(Json(json!({ "ok": true })))
}
