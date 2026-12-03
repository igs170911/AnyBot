//! Allow rules made from a skill: its scripts (FR-skill-16) and `allowed-tools` (FR-skill-17).

use anybot_skills::trust::{self, Made};
use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

#[derive(Deserialize)]
pub(super) struct ForBot {
    /// One Bot; left out, the rules go to every Bot (the skills page is not per Bot).
    bot: Option<i64>,
}

fn view(m: &Made) -> Value {
    let rules: Vec<Value> = m
        .rules
        .iter()
        .map(|r| json!({ "id": r.id, "category": r.category, "action": r.action, "target": r.target }))
        .collect();
    json!({ "rules": rules, "skipped": m.skipped })
}

fn made(m: Result<Option<Made>, anybot_skills::Error>) -> Result<Json<Value>, ApiError> {
    match m {
        Ok(Some(m)) => Ok(Json(view(&m))),
        Ok(None) => Err(ApiError::missing("not_found_skill")),
        Err(e) => Err(ApiError::bad_request(e.to_string())),
    }
}

/// 「Trust this skill's scripts」 for one Bot.
pub(super) async fn scripts(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(b): Json<ForBot>,
) -> Result<Json<Value>, ApiError> {
    let data = anybot_tools::paths::data_dir(state.db());
    match b.bot {
        Some(bot) => {
            super::check_bot(&state, bot).await?;
            made(trust::trust_scripts(state.db(), &data, id, bot).await)
        }
        None => made(trust::shared::trust_scripts_everywhere(state.db(), &data, id).await),
    }
}

/// What the skill's `allowed-tools` lists; shown, never applied by itself.
pub(super) async fn tools(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    if state.db().skill_get(id).await?.is_none() {
        return Err(ApiError::missing("not_found_skill"));
    }
    let tools = trust::allowed_tools(state.db(), id)
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    Ok(Json(json!({ "tools": tools })))
}

/// 「Add rules like this」 for one Bot.
pub(super) async fn tool_rules(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(b): Json<ForBot>,
) -> Result<Json<Value>, ApiError> {
    match b.bot {
        Some(bot) => {
            super::check_bot(&state, bot).await?;
            made(trust::trust_tools(state.db(), id, bot).await)
        }
        None => made(trust::shared::trust_tools_everywhere(state.db(), id).await),
    }
}
