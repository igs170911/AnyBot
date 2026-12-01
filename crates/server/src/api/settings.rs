//! `/api/settings/{key}`: read and change one setting.

#[cfg(test)]
mod tests;

use anybot_core::{Scope, SettingError};
use anybot_store::{Device, Error, Source, Target, ViewCtx};
use axum::extract::{Path, State};
use axum::routing::get;
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/settings/{key}", get(read).put(write))
}

#[derive(Deserialize)]
struct PutBody {
    value: Value,
}

fn source_name(s: Source) -> &'static str {
    match s {
        Source::Bot => "bot",
        Source::Default => "default",
        Source::Device => "device",
        Source::System => "system",
        Source::Builtin => "builtin",
    }
}

fn map_error(e: Error) -> ApiError {
    match e {
        Error::Setting(SettingError::UnknownKey(_)) => {
            ApiError::new(axum::http::StatusCode::NOT_FOUND, e.to_string())
        }
        Error::Setting(_) | Error::BadTarget(_) => ApiError::bad_request(e.to_string()),
        other => other.into(),
    }
}

async fn current(state: &AppState, key: &str, device: &Device) -> Result<Json<Value>, ApiError> {
    let ctx = ViewCtx {
        bot: None,
        device: Some(device.id.clone()),
    };
    let (value, source) = state.db().get_setting(key, ctx).await.map_err(map_error)?;
    Ok(Json(
        json!({ "value": value, "source": source_name(source) }),
    ))
}

async fn read(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    Path(key): Path<String>,
) -> Result<Json<Value>, ApiError> {
    current(&state, &key, &device).await
}

async fn write(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    Path(key): Path<String>,
    Json(body): Json<PutBody>,
) -> Result<Json<Value>, ApiError> {
    let def = anybot_core::find(&key)
        .ok_or_else(|| map_error(Error::Setting(SettingError::UnknownKey(key.clone()))))?;
    let target = match def.scope {
        Scope::System => Target::System,
        Scope::Device => Target::Device(device.id.clone()),
        Scope::Bot => return Err(ApiError::bad_request("這個設定要指定 Bot")),
    };
    state
        .db()
        .set_setting(&key, target, body.value, &format!("device:{}", device.id))
        .await
        .map_err(map_error)?;
    current(&state, &key, &device).await
}
