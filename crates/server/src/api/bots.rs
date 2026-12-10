//! `/api/bots`: create, edit, delete and restore Bots, set their models, list templates.

mod edit;
mod members;
mod models;
mod pack;
mod stop;
#[cfg(test)]
mod tests;

use anybot_store::{Bot, Error, NewBot, Target};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;
use anybot_store::Device;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/bots", get(list).post(create))
        .route("/bot-templates", get(templates))
        .route("/bots/{id}", get(read).put(edit::update).delete(remove))
        .route("/bots/import", post(pack::import))
        .route("/bots/{id}/copy", post(pack::copy))
        .route("/bots/{id}/export", get(pack::export))
        .route("/bots/{id}/restore", post(restore))
        .route("/bots/{id}/stop", post(stop::stop))
        .route("/bots/{id}/models", put(models::set_models))
        .route("/bots/{id}/members", put(members::set_members))
}

fn not_found() -> ApiError {
    ApiError::missing("not_found_bot")
}

fn map_error(e: Error) -> ApiError {
    match e {
        // A missing section in a request is the caller's mistake, not a missing page.
        Error::NoSuchGroup(_) => ApiError::bad("not_found_group"),
        other => other.into(),
    }
}

fn view(b: &Bot) -> Value {
    json!({
        "id": b.id,
        "name": b.name,
        "description": b.description,
        "instructions": b.instructions,
        "face": b.face.to_json(),
        "pinned": b.pinned,
        "sort": b.sort,
        "group_id": b.group_id,
        "kind": b.kind,
        "members": [],
        "deleted": b.deleted_ms.is_some(),
        "purge_at_ms": b.deleted_ms.map(|d| d + anybot_store::BOT_KEEP_DELETED_DAYS * 86_400_000),
    })
}

async fn detail(state: &AppState, bot: &Bot) -> Result<Json<Value>, ApiError> {
    let models = state.db().get_bot_models(bot.id).await.map_err(map_error)?;
    let mut v = view(bot);
    v["threads"] = json!(
        state
            .db()
            .bot_thread_ids(bot.id)
            .await
            .map_err(map_error)?
            .len()
    );
    v["members"] = json!(state.db().group_members(bot.id).await.map_err(map_error)?);
    v["models"] = models::models_view(&models);
    Ok(Json(v))
}

/// A name of 1 to 60 characters, trimmed.
fn checked_name(name: &str) -> Result<String, ApiError> {
    let name = name.trim().to_owned();
    anybot_core::check_bot_text(&name, "", "").map_err(ApiError::bad)?;
    Ok(name)
}

#[derive(Deserialize)]
struct ListQuery {
    #[serde(default)]
    deleted: bool,
}

async fn list(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, ApiError> {
    let bots = state.db().list_bots(q.deleted).await.map_err(map_error)?;
    let unread = state
        .db()
        .bots_with_unread(&device.id)
        .await
        .map_err(map_error)?;
    let waiting = state.db().bots_waiting().await.map_err(map_error)?;
    let activity = state.db().bot_activity().await.map_err(map_error)?;
    let members = state.db().all_group_members().await.map_err(map_error)?;
    let views = bots.iter().map(|b| {
        let mut v = view(b);
        if let Some((_, ids)) = members.iter().find(|(chat, _)| *chat == b.id) {
            v["members"] = json!(ids);
        }
        if unread.contains(&b.id) {
            v["unread"] = json!(true);
        }
        if waiting.contains(&b.id) {
            v["waiting"] = json!(true);
        }
        if let Some(a) = activity.iter().find(|a| a.bot_id == b.id) {
            v["last_active_ms"] = json!(a.at_ms);
            v["last_line"] = json!(a.line);
        }
        v
    });
    Ok(Json(json!({ "bots": views.collect::<Vec<_>>() })))
}

async fn read(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Json<Value>, ApiError> {
    let bot = state
        .db()
        .get_bot(id)
        .await
        .map_err(map_error)?
        .ok_or_else(not_found)?;
    detail(&state, &bot).await
}

#[derive(Deserialize)]
struct CreateBody {
    /// Required for a Bot; a group without one is called `群組聊天`.
    name: Option<String>,
    template: Option<String>,
    /// `bot` (default) or `group`.
    kind: Option<String>,
    /// Group only: member ids; absent means the first three Bots.
    members: Option<Vec<i64>>,
}

async fn create_group(state: &AppState, body: CreateBody) -> Result<Json<Value>, ApiError> {
    let name = body.name.as_deref().map(checked_name).transpose()?;
    let chat = state
        .db()
        .create_group_chat(name, body.members)
        .await
        .map_err(map_error)?;
    detail(state, &chat).await
}

async fn create(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    Json(body): Json<CreateBody>,
) -> Result<Json<Value>, ApiError> {
    match body.kind.as_deref() {
        None | Some("bot") => {}
        Some("group") => return create_group(&state, body).await,
        Some(_) => return Err(ApiError::bad("bad_kind")),
    }
    let name = checked_name(body.name.as_deref().unwrap_or_default())?;
    let id = body.template.as_deref().unwrap_or("blank");
    let lang = crate::lang::of_device(&state, &device.id).await;
    let t = anybot_core::template(id).ok_or_else(|| ApiError::bad("bad_template"))?;
    // The blank template has no face of its own: the name decides.
    let face = if t.id == "blank" {
        anybot_core::face_from_name(&name)
    } else {
        t.face()
    };
    // A new Bot is never pinned: you pin it by hand from its menu (使用者 12-04).
    let bot = state
        .db()
        .create_bot(NewBot {
            name,
            description: t.description(lang).to_owned(),
            instructions: t.instructions(lang).to_owned(),
            face,
            pinned: false,
            sort: None,
            group_id: None,
        })
        .await
        .map_err(map_error)?;
    let actor = format!("device:{}", device.id);
    let (files, browser, screen) = t.tools;
    for (key, on) in [
        ("bot.tools.files", files),
        ("bot.tools.browser", browser),
        ("bot.tools.screen", screen),
    ] {
        if on {
            let target = Target::Bot(bot.id);
            let r = state.db().set_setting(key, target, json!(true), &actor);
            r.await.map_err(map_error)?;
        }
    }
    detail(&state, &bot).await
}

async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    // what is running stops first, so nothing keeps working for a deleted Bot
    stop::stop_bot(&state, id).await?;
    if !state.db().delete_bot(id).await.map_err(map_error)? {
        return Err(not_found());
    }
    // its own browser profiles go with it, logins and all (#532)
    for profile in state.db().delete_own_browser_profiles(id).await? {
        state.browser().remove_profile(profile).await;
        super::browser::log(&state, "delete", profile, "").await;
    }
    // and its profiles on the hands: the connected ones now, the others when they connect
    state.hub().send_bots().await;
    Ok(Json(json!({ "ok": true })))
}

async fn restore(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let bot = state
        .db()
        .restore_bot(id)
        .await
        .map_err(map_error)?
        .ok_or_else(not_found)?;
    detail(&state, &bot).await
}

async fn templates(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
) -> Json<Value> {
    let lang = crate::lang::of_device(&state, &device.id).await;
    let all: Vec<Value> = anybot_core::TEMPLATES
        .iter()
        .map(|t| {
            json!({
                "id": t.id,
                "label": t.label(lang),
                "description": t.description(lang),
                "face": t.face().to_json(),
            })
        })
        .collect();
    Json(json!({ "templates": all }))
}
