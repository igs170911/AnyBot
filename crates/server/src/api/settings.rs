//! `/api/settings`: read, change and reset settings; Bot settings take `?bot=<id|default>`.

#[cfg(test)]
mod tests;

use anybot_core::{Scope, SettingError};
use anybot_store::{Device, Error, Source, Target, ViewCtx};
use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/settings", get(list))
        .route("/settings/{key}", get(read).put(write).delete(reset))
}

/// Which Bot a request is about: an id, or `default` for all Bots.
#[derive(Deserialize)]
struct BotQuery {
    bot: Option<String>,
}

impl BotQuery {
    /// `None` if the request is not about a Bot.
    async fn target(&self, state: &AppState) -> Result<Option<Target>, ApiError> {
        let Some(bot) = self.bot.as_deref() else {
            return Ok(None);
        };
        if bot == "default" {
            return Ok(Some(Target::Default));
        }
        let id: i64 = bot
            .parse()
            .map_err(|_| ApiError::bad_request("不認得的 Bot"))?;
        if state.db().get_bot(id).await?.is_none() {
            return Err(ApiError::new(
                axum::http::StatusCode::NOT_FOUND,
                "找不到這個 Bot",
            ));
        }
        Ok(Some(Target::Bot(id)))
    }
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

async fn current_value(
    state: &AppState,
    key: &str,
    device: &Device,
    bot: Option<&Target>,
) -> Result<Value, ApiError> {
    let ctx = ViewCtx {
        bot: match bot {
            Some(Target::Bot(id)) => Some(*id),
            _ => None,
        },
        device: Some(device.id.clone()),
    };
    let (value, source) = state.db().get_setting(key, ctx).await.map_err(map_error)?;
    Ok(json!({ "value": value, "source": source_name(source) }))
}

async fn current(
    state: &AppState,
    key: &str,
    device: &Device,
    bot: Option<&Target>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(current_value(state, key, device, bot).await?))
}

async fn read(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    Path(key): Path<String>,
    Query(q): Query<BotQuery>,
) -> Result<Json<Value>, ApiError> {
    let bot = q.target(&state).await?;
    current(&state, &key, &device, bot.as_ref()).await
}

/// All Bot settings as seen by the Bot in `?bot=` (or the shared default).
async fn list(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    Query(q): Query<BotQuery>,
) -> Result<Json<Value>, ApiError> {
    let bot = q
        .target(&state)
        .await?
        .ok_or_else(|| ApiError::bad_request("要指定 Bot"))?;
    let mut out = serde_json::Map::new();
    for def in anybot_core::SETTINGS
        .iter()
        .filter(|d| d.scope == Scope::Bot)
    {
        out.insert(
            def.key.to_owned(),
            current_value(&state, def.key, &device, Some(&bot)).await?,
        );
    }
    Ok(Json(json!({ "settings": out })))
}

async fn reset(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    Path(key): Path<String>,
    Query(q): Query<BotQuery>,
) -> Result<Json<Value>, ApiError> {
    let bot = q
        .target(&state)
        .await?
        .ok_or_else(|| ApiError::bad_request("只有 Bot 的設定可以還原"))?;
    state
        .db()
        .reset_setting(&key, bot.clone(), &format!("device:{}", device.id))
        .await
        .map_err(map_error)?;
    current(&state, &key, &device, Some(&bot)).await
}

async fn write(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    Path(key): Path<String>,
    Query(q): Query<BotQuery>,
    Json(body): Json<PutBody>,
) -> Result<Json<Value>, ApiError> {
    let bot = q.target(&state).await?;
    let def = anybot_core::find(&key)
        .ok_or_else(|| map_error(Error::Setting(SettingError::UnknownKey(key.clone()))))?;
    let target = match def.scope {
        Scope::System => Target::System,
        Scope::Device => Target::Device(device.id.clone()),
        Scope::Bot => bot
            .clone()
            .ok_or_else(|| ApiError::bad_request("這個設定要指定 Bot"))?,
    };
    state
        .db()
        .set_setting(&key, target, body.value, &format!("device:{}", device.id))
        .await
        .map_err(map_error)?;
    current(&state, &key, &device, bot.as_ref()).await
}
