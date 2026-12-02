//! `/api/bots/:id/models`: the main model and fallbacks of a Bot.

use anybot_store::BotModel;
use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{map_error, not_found};
use crate::error::ApiError;
use crate::state::AppState;

const THINKING: &[&str] = &["auto", "fast", "balanced", "deep"];

fn model_view(m: &BotModel) -> Value {
    json!({ "provider_id": m.provider_id, "model": m.model, "thinking": m.thinking })
}

pub(super) fn models_view(models: &[BotModel]) -> Value {
    let main = models.iter().find(|m| m.rank == 0).map(model_view);
    let fallbacks: Vec<Value> = models
        .iter()
        .filter(|m| m.rank > 0)
        .map(model_view)
        .collect();
    json!({ "main": main, "fallbacks": fallbacks })
}

#[derive(Deserialize)]
pub(super) struct ModelBody {
    provider_id: i64,
    model: String,
    #[serde(default = "auto")]
    thinking: String,
}

fn auto() -> String {
    "auto".to_owned()
}

#[derive(Deserialize)]
pub(super) struct ModelsBody {
    main: Option<ModelBody>,
    #[serde(default)]
    fallbacks: Vec<ModelBody>,
}

/// The model must be on the service's list, unless there is no list to go by:
/// it is empty (never tested, or the service gives none) or the last test
/// failed. Then the name the user typed is taken as it is.
async fn check_model(state: &AppState, m: &ModelBody) -> Result<(), ApiError> {
    if m.model.trim().is_empty() {
        return Err(ApiError::bad("pick_model"));
    }
    if !THINKING.contains(&m.thinking.as_str()) {
        return Err(ApiError::bad("bad_thinking"));
    }
    let p = state
        .db()
        .get_provider(m.provider_id)
        .await
        .map_err(map_error)?
        .ok_or_else(|| ApiError::bad("not_found_provider"))?;
    if !p.models.is_empty() && p.last_test_ok != Some(false) && !p.models.contains(&m.model) {
        return Err(
            ApiError::bad("provider_no_model").with(&[("provider", &p.name), ("model", &m.model)])
        );
    }
    Ok(())
}

pub(super) async fn set_models(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<ModelsBody>,
) -> Result<Json<Value>, ApiError> {
    let chat = state.db().get_bot(id).await.map_err(map_error)?;
    if chat.is_some_and(|b| b.kind == "group") {
        return Err(ApiError::bad("group_no_model"));
    }
    if body.fallbacks.len() > 3 {
        return Err(ApiError::bad("too_many_models"));
    }
    if body.main.is_none() && !body.fallbacks.is_empty() {
        return Err(ApiError::bad("fallback_needs_main"));
    }
    let mut models = Vec::new();
    for (rank, m) in (0_i64..).zip(body.main.iter().chain(&body.fallbacks)) {
        check_model(&state, m).await?;
        models.push(BotModel {
            rank,
            provider_id: m.provider_id,
            model: m.model.clone(),
            thinking: m.thinking.clone(),
        });
    }
    if !state
        .db()
        .set_bot_models(id, models)
        .await
        .map_err(map_error)?
    {
        return Err(not_found());
    }
    let saved = state.db().get_bot_models(id).await.map_err(map_error)?;
    Ok(Json(models_view(&saved)))
}
