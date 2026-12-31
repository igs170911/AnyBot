//! `/api/skills` and `/api/bots/{id}/skills`: the skill library and what a Bot knows of it.

mod install;
#[cfg(test)]
mod install_tests;
mod library;
#[cfg(test)]
mod library_tests;
mod trust;

#[cfg(test)]
mod tests;

use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/bots/{id}/skills", get(of_bot))
        .route("/bots/{id}/skill-ticks", get(ticks).put(set_ticks))
        .route("/skills", get(list))
        .route("/skills/{id}", get(library::detail).delete(library::delete))
        .route("/skills/{id}/file", get(library::file))
        .route("/skills/{id}/md", put(library::edit))
        .route("/skills/{id}/diff", get(library::changes))
        .route("/skills/{id}/restore", post(library::restore))
        .route("/skills/{id}/undelete", post(library::undelete))
        .route("/skills/{id}/export", get(library::export))
        .route("/skills/{id}/enabled", put(set_enabled))
        .route("/skills/{id}/slash", put(set_slash))
        .route("/skills/{id}/trust", post(trust::scripts))
        .route("/skills/{id}/allowed-tools", get(trust::tools))
        .route("/skills/{id}/allowed-tools/rules", post(trust::tool_rules))
        .merge(install::routes())
}

async fn check_bot(state: &AppState, id: i64) -> Result<(), ApiError> {
    if state.db().get_bot(id).await?.is_none() {
        return Err(ApiError::missing("not_found_bot"));
    }
    Ok(())
}

/// The skills a Bot is offered, for the 「/」 menu of its chat (FR-chat-6).
async fn of_bot(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    check_bot(&state, id).await?;
    let list = anybot_skills::slash_entries(state.db(), id).await;
    let skills: Vec<Value> = list
        .iter()
        .map(
            |s| json!({ "id": s.id, "name": s.name, "description": s.description, "hint": s.hint, "manual": s.manual }),
        )
        .collect();
    Ok(Json(json!({ "skills": skills })))
}

/// The skills ticked for a Bot (used when its 「skills」 setting is 「only the ticked」).
async fn ticks(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    check_bot(&state, id).await?;
    let ids = state.db().skill_ticks_of_bot(id).await?;
    Ok(Json(json!({ "ids": ids })))
}

#[derive(Deserialize)]
struct Ticks {
    ids: Vec<i64>,
}

async fn set_ticks(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<Ticks>,
) -> Result<Json<Value>, ApiError> {
    check_bot(&state, id).await?;
    state.db().skill_set_ticks(id, body.ids).await?;
    let ids = state.db().skill_ticks_of_bot(id).await?;
    Ok(Json(json!({ "ids": ids })))
}

#[derive(Deserialize)]
struct ListQuery {
    #[serde(default)]
    deleted: bool,
}

/// Serialize skill quality statistics into the API JSON shape.
pub(super) fn stats_json(st: &anybot_store::SkillStats) -> Value {
    json!({
        "ok": st.ok,
        "failed": st.failed,
        "stopped": st.stopped,
        "current_ok": st.current_ok,
        "current_failed": st.current_failed,
        "fail_streak": st.fail_streak,
        "needs_attention": st.needs_attention(),
    })
}

/// The library: name, one line, where it came from, on or off, how often used.
async fn list(
    State(state): State<AppState>,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, ApiError> {
    let rows = state.db().skills_list(q.deleted).await?;
    let all_stats = state.db().skill_stats_all().await?;
    let mut skills: Vec<Value> = Vec::new();
    for s in &rows {
        let (manual, slash_visible) = anybot_skills::slash_visibility(state.db(), s).await;
        let st = all_stats.get(&s.id).copied().unwrap_or_default();
        skills.push({
            json!({
                "id": s.id, "name": s.name, "description": s.description, "source": s.source,
                "enabled": s.enabled, "version": s.version, "uses": s.uses,
                "scripts": s.scripts, "last_used_ms": s.last_used_ms,
                "last_thread_id": s.last_thread_id, "deleted_ms": s.deleted_ms,
                "manual": manual, "slash_visible": slash_visible, "stats": stats_json(&st),
            })
        });
    }
    Ok(Json(json!({ "skills": skills })))
}

#[derive(Deserialize)]
struct Enabled {
    enabled: bool,
}

/// Turn a skill on or off for every Bot (FR-skill-10); who knows it is not touched (FR-skill-22).
async fn set_enabled(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<Enabled>,
) -> Result<Json<Value>, ApiError> {
    if !state.db().skill_set_enabled(id, body.enabled).await? {
        return Err(ApiError::missing("not_found_skill"));
    }
    Ok(Json(json!({ "id": id, "enabled": body.enabled })))
}

#[derive(Deserialize)]
struct SlashVisible {
    visible: bool,
}

/// Show or hide a skill in the chat `/` menu (`INV-evo-4`).
async fn set_slash(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<SlashVisible>,
) -> Result<Json<Value>, ApiError> {
    if !state.db().skill_set_slash_visible(id, body.visible).await? {
        return Err(ApiError::missing("not_found_skill"));
    }
    let s = state
        .db()
        .skill_get(id)
        .await?
        .ok_or_else(|| ApiError::missing("not_found_skill"))?;
    let (_, slash_visible) = anybot_skills::slash_visibility(state.db(), &s).await;
    Ok(Json(json!({ "id": id, "slash_visible": slash_visible })))
}
