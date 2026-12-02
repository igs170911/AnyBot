//! `/api/bots`: create, edit, delete and restore Bots, set their models, list templates.

#[cfg(test)]
mod tests;

use anybot_core::Face;
use anybot_store::{Bot, BotModel, Error, NewBot, Target};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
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
        .route("/bots/{id}", get(read).put(update).delete(remove))
        .route("/bots/{id}/restore", post(restore))
        .route("/bots/{id}/models", put(set_models))
        .route("/bots/{id}/members", put(set_members))
}

const THINKING: &[&str] = &["auto", "fast", "balanced", "deep"];

fn not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "找不到這個 Bot")
}

fn map_error(e: Error) -> ApiError {
    match e {
        Error::BotNameTaken(_) => ApiError::conflict(e.to_string()),
        Error::TooManyModels
        | Error::NoSuchProvider(_)
        | Error::NoSuchGroup(_)
        | Error::GroupTooSmall
        | Error::BadMembers => ApiError::bad_request(e.to_string()),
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
    })
}

fn model_view(m: &BotModel) -> Value {
    json!({ "provider_id": m.provider_id, "model": m.model, "thinking": m.thinking })
}

fn models_view(models: &[BotModel]) -> Value {
    let main = models.iter().find(|m| m.rank == 0).map(model_view);
    let fallbacks: Vec<Value> = models
        .iter()
        .filter(|m| m.rank > 0)
        .map(model_view)
        .collect();
    json!({ "main": main, "fallbacks": fallbacks })
}

async fn detail(state: &AppState, bot: &Bot) -> Result<Json<Value>, ApiError> {
    let models = state.db().get_bot_models(bot.id).await.map_err(map_error)?;
    let mut v = view(bot);
    v["members"] = json!(state.db().group_members(bot.id).await.map_err(map_error)?);
    v["models"] = models_view(&models);
    Ok(Json(v))
}

/// A name of 1 to 60 characters, trimmed.
fn checked_name(name: &str) -> Result<String, ApiError> {
    let name = name.trim().to_owned();
    if name.is_empty() || name.chars().count() > 60 {
        return Err(ApiError::bad_request("名稱要 1 到 60 個字"));
    }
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
        Some(_) => return Err(ApiError::bad_request("不認得的種類")),
    }
    let name = checked_name(body.name.as_deref().unwrap_or_default())?;
    let id = body.template.as_deref().unwrap_or("blank");
    let t = anybot_core::template(id).ok_or_else(|| ApiError::bad_request("不認得的範本"))?;
    // The blank template has no face of its own: the name decides.
    let face = if t.id == "blank" {
        anybot_core::face_from_name(&name)
    } else {
        t.face()
    };
    // Only the very first Bot starts in the rail; later ones are pinned by hand.
    let first = state
        .db()
        .list_bots(false)
        .await
        .map_err(map_error)?
        .is_empty();
    let bot = state
        .db()
        .create_bot(NewBot {
            name,
            description: t.description.to_owned(),
            instructions: t.instructions.to_owned(),
            face,
            pinned: first,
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

#[derive(Deserialize)]
struct UpdateBody {
    name: Option<String>,
    description: Option<String>,
    instructions: Option<String>,
    face: Option<Value>,
    pinned: Option<bool>,
    sort: Option<i64>,
    /// Absent keeps the section, `null` takes the Bot out of it.
    #[serde(default, deserialize_with = "present")]
    group_id: Option<Option<i64>>,
}

fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<i64>>, D::Error> {
    Option::<i64>::deserialize(d).map(Some)
}

/// Fields not in the body keep their stored value.
fn merged(old: &Bot, b: UpdateBody) -> Result<NewBot, ApiError> {
    let face = match b.face {
        Some(v) => Face::from_json(&v).map_err(|e| ApiError::bad_request(e.to_string()))?,
        None => old.face.clone(),
    };
    let description = b.description.unwrap_or_else(|| old.description.clone());
    let instructions = b.instructions.unwrap_or_else(|| old.instructions.clone());
    if description.chars().count() > 200 {
        return Err(ApiError::bad_request("簡介最多 200 個字"));
    }
    if instructions.chars().count() > 20_000 {
        return Err(ApiError::bad_request("指示最多 20000 個字"));
    }
    Ok(NewBot {
        name: match b.name {
            Some(n) => checked_name(&n)?,
            None => old.name.clone(),
        },
        description,
        instructions,
        face,
        pinned: b.pinned.unwrap_or(old.pinned),
        sort: Some(b.sort.unwrap_or(old.sort)),
        group_id: b.group_id.unwrap_or(old.group_id),
    })
}

async fn update(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<UpdateBody>,
) -> Result<Json<Value>, ApiError> {
    let old = state
        .db()
        .get_bot(id)
        .await
        .map_err(map_error)?
        .ok_or_else(not_found)?;
    let fields = merged(&old, body)?;
    let bot = state
        .db()
        .update_bot(id, fields)
        .await
        .map_err(map_error)?
        .ok_or_else(not_found)?;
    detail(&state, &bot).await
}

async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    if !state.db().delete_bot(id).await.map_err(map_error)? {
        return Err(not_found());
    }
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

#[derive(Deserialize)]
struct ModelBody {
    provider_id: i64,
    model: String,
    #[serde(default = "auto")]
    thinking: String,
}

fn auto() -> String {
    "auto".to_owned()
}

#[derive(Deserialize)]
struct ModelsBody {
    main: Option<ModelBody>,
    #[serde(default)]
    fallbacks: Vec<ModelBody>,
}

/// The model must be on the service's list, unless there is no list to go by:
/// it is empty (never tested, or the service gives none) or the last test
/// failed. Then the name the user typed is taken as it is.
async fn check_model(state: &AppState, m: &ModelBody) -> Result<(), ApiError> {
    if m.model.trim().is_empty() {
        return Err(ApiError::bad_request("要選一個模型"));
    }
    if !THINKING.contains(&m.thinking.as_str()) {
        return Err(ApiError::bad_request("不認得的思考程度"));
    }
    let p = state
        .db()
        .get_provider(m.provider_id)
        .await
        .map_err(map_error)?
        .ok_or_else(|| ApiError::bad_request("找不到這個服務"))?;
    if !p.models.is_empty() && p.last_test_ok != Some(false) && !p.models.contains(&m.model) {
        return Err(ApiError::bad_request(format!(
            "{} 沒有 {} 這個模型",
            p.name, m.model
        )));
    }
    Ok(())
}

async fn set_models(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<ModelsBody>,
) -> Result<Json<Value>, ApiError> {
    let chat = state.db().get_bot(id).await.map_err(map_error)?;
    if chat.is_some_and(|b| b.kind == "group") {
        return Err(ApiError::bad_request(
            "群組聊天沒有自己的模型，由成員各自回答",
        ));
    }
    if body.fallbacks.len() > 3 {
        return Err(ApiError::bad_request(Error::TooManyModels.to_string()));
    }
    if body.main.is_none() && !body.fallbacks.is_empty() {
        return Err(ApiError::bad_request("備援要有主要模型才有用"));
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

#[derive(Deserialize)]
struct MembersBody {
    members: Vec<i64>,
}

async fn set_members(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<MembersBody>,
) -> Result<Json<Value>, ApiError> {
    if !state
        .db()
        .set_group_members(id, body.members)
        .await
        .map_err(map_error)?
    {
        return Err(not_found());
    }
    let saved = state.db().group_members(id).await.map_err(map_error)?;
    Ok(Json(json!({ "members": saved })))
}

async fn templates() -> Json<Value> {
    let all: Vec<Value> = anybot_core::TEMPLATES
        .iter()
        .map(|t| {
            json!({
                "id": t.id,
                "label": t.label,
                "description": t.description,
                "face": t.face().to_json(),
            })
        })
        .collect();
    Json(json!({ "templates": all }))
}
