//! `/api/threads/{id}/agent-commands`: the `/` commands of the external agent a conversation talks to.

use anybot_provider::AgentCommand;
use axum::Json;
use axum::extract::{Path, State};
use serde_json::{Value, json};

use super::agent;
use crate::error::ApiError;
use crate::state::AppState;

/// `{agent, commands}`: the agent's name and what it lists for the folder the conversation works in; nothing when
/// the Bot's model is no external agent, or its last test failed (it would be started again for every `/`).
pub(super) async fn list(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let (agent, commands) = of(&state, id).await?.unwrap_or_default();
    Ok(Json(json!({ "agent": agent, "commands": commands })))
}

async fn of(state: &AppState, id: i64) -> Result<Option<(String, Vec<AgentCommand>)>, ApiError> {
    let db = state.db();
    let missing = || ApiError::missing("not_found_thread");
    let bot = db.get_thread(id).await?.ok_or_else(missing)?.bot_id;
    let models = db.get_bot_models(bot).await?;
    let Some(main) = models.iter().find(|m| m.rank == 0) else {
        return Ok(None);
    };
    let Some(p) = db.get_provider(main.provider_id).await? else {
        return Ok(None);
    };
    let failed = p.test_state.as_deref().is_some_and(|s| s != "ok");
    let kind = p.agent_kind.as_deref().and_then(anybot_core::agent_kind);
    let Some(kind) = kind.filter(|_| p.mode == "agent" && !failed) else {
        return Ok(None);
    };
    let Ok(acp) = agent::client(db, state.acp(), &p) else {
        return Ok(None);
    };
    // a project folder that is gone is not made again just to ask
    let Ok(dir) = anybot_files::ensure_work_dir(db, bot, Some(id)).await else {
        return Ok(None);
    };
    Ok(Some((kind.name.to_owned(), acp.commands(&dir).await)))
}
