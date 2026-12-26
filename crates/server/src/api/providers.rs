//! `/api/providers`: the model services, and testing a connection.

mod agent;
mod clients;
mod commands;
mod installed;
mod templates;
mod testing;
#[cfg(test)]
mod tests;
mod usage;

use anybot_provider::Locality;
use anybot_store::{NewProvider, Provider};
use axum::extract::{Path, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub use clients::{saved_client, saved_client_of};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/providers", get(list).post(create))
        .route("/providers/templates", get(templates::templates))
        .route("/providers/test", post(testing::test_address))
        .route("/providers/{id}", put(update).delete(remove))
        .route("/providers/{id}/restore", post(restore))
        .route("/providers/{id}/test", post(testing::test_saved))
        .route("/threads/{id}/agent-commands", get(commands::list))
        .route("/providers/{id}/usage", get(usage::get))
        .route("/providers/{id}/usage/refresh", post(usage::refresh))
}

#[derive(Deserialize)]
struct Body {
    #[serde(default)]
    name: String,
    #[serde(default = "openai")]
    protocol: String,
    #[serde(default)]
    base_url: String,
    /// `api` (default) or `agent`.
    #[serde(default = "api_mode")]
    mode: String,
    /// Which external agent, in `agent` mode.
    agent_kind: Option<String>,
    /// A start command replacing the default, in `agent` mode.
    launch: Option<String>,
    /// New key; empty or missing leaves the stored key alone.
    key: Option<String>,
    /// Forget the stored key.
    #[serde(default)]
    clear_key: bool,
}

/// What a save does to the service's key.
enum KeyChange {
    Keep,
    Set(String),
    Clear,
}

pub(super) fn openai() -> String {
    "openai".to_owned()
}

fn api_mode() -> String {
    "api".to_owned()
}

fn view(p: &Provider) -> Value {
    // An external agent talks to the cloud through the user's subscription.
    let locality = match anybot_provider::locality(&p.base_url) {
        _ if p.mode == "agent" => "cloud",
        Locality::Local => "local",
        Locality::Lan => "lan",
        Locality::Cloud => "cloud",
    };
    let kind = p.agent_kind.as_deref().and_then(anybot_core::agent_kind);
    json!({
        "mode": p.mode,
        "agent_kind": p.agent_kind,
        "launch": p.launch,
        "test_state": p.test_state,
        "test_message": p.test_message.as_deref().filter(|_| agent::level_of(p).is_none()),
        "level": agent::level_of(p),
        "command": kind.map(|k| p.launch.as_deref().unwrap_or(k.command)),
        "login": kind.map(|k| k.login),
        "id": p.id,
        "name": p.name,
        "protocol": p.protocol,
        "base_url": p.base_url,
        "locality": locality,
        "models": p.models,
        "model_count": p.models.len(),
        "last_test_ok": p.last_test_ok,
        "has_key": p.key_secret_id.is_some(),
        "plan": usage::plan_view(p.plan.as_ref()),
    })
}

/// Check the fields of a request body.
fn checked(body: Body) -> Result<(NewProvider, KeyChange), ApiError> {
    let key = body.key.as_deref().map(str::trim).unwrap_or_default();
    let change = if !key.is_empty() {
        KeyChange::Set(key.to_owned())
    } else if body.clear_key {
        KeyChange::Clear
    } else {
        KeyChange::Keep
    };
    if body.mode == "agent" {
        return checked_agent(body, change);
    }
    let name = body.name.trim().to_owned();
    if name.is_empty() || name.chars().count() > 60 {
        return Err(ApiError::bad("name_length"));
    }
    if !matches!(body.protocol.as_str(), "openai" | "anthropic") {
        return Err(ApiError::bad("bad_protocol"));
    }
    let base_url = anybot_provider::normalize_base_url(&body.base_url)
        .ok_or_else(|| ApiError::bad("bad_url"))?;
    Ok((NewProvider::api(name, body.protocol, base_url), change))
}

/// The fields of an external agent: no address, no key, a known kind. An
/// empty name means the kind's own name.
fn checked_agent(body: Body, change: KeyChange) -> Result<(NewProvider, KeyChange), ApiError> {
    if !matches!(change, KeyChange::Keep) {
        return Err(ApiError::bad("agent_no_key"));
    }
    let kind = body
        .agent_kind
        .as_deref()
        .and_then(anybot_core::agent_kind)
        .ok_or_else(|| ApiError::bad("bad_agent_kind"))?;
    let name = match body.name.trim() {
        "" => kind.name.to_owned(),
        n if n.chars().count() <= 60 => n.to_owned(),
        _ => return Err(ApiError::bad("name_length")),
    };
    let launch = body
        .launch
        .map(|l| l.trim().to_owned())
        .filter(|l| !l.is_empty() && l != kind.command);
    let fields = NewProvider {
        name,
        protocol: "acp".into(),
        base_url: String::new(),
        mode: "agent".into(),
        agent_kind: Some(kind.id.to_owned()),
        launch,
    };
    Ok((fields, change))
}

async fn list(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let all = state.db().list_providers().await?;
    Ok(Json(
        json!({ "providers": all.iter().map(view).collect::<Vec<_>>() }),
    ))
}

async fn create(
    State(state): State<AppState>,
    Json(body): Json<Body>,
) -> Result<Json<Value>, ApiError> {
    let (fields, change) = checked(body)?;
    let name = fields.name.clone();
    let p = state.db().add_provider(fields).await?;
    if let KeyChange::Set(key) = change
        && let Err(e) = state
            .vault()
            .set_provider_key(state.db(), p.id, &name, &key)
            .await
    {
        // Do not leave a service behind that the user thinks has a key.
        state.db().delete_provider(p.id).await?;
        return Err(e.into());
    }
    let p = state.db().get_provider(p.id).await?.ok_or_else(not_found)?;
    Ok(Json(view(&p)))
}

async fn update(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<Body>,
) -> Result<Json<Value>, ApiError> {
    let (fields, change) = checked(body)?;
    let name = fields.name.clone();
    let existing = state.db().get_provider(id).await?.ok_or_else(not_found)?;
    if existing.mode != fields.mode {
        return Err(ApiError::bad("provider_mode_switch"));
    }
    if !state.db().update_provider(id, fields).await? {
        return Err(not_found());
    }
    match change {
        KeyChange::Keep => {}
        KeyChange::Clear => {
            state.db().clear_provider_key(id).await?;
        }
        KeyChange::Set(key) => {
            state
                .vault()
                .set_provider_key(state.db(), id, &name, &key)
                .await?;
        }
    }
    let p = state.db().get_provider(id).await?.ok_or_else(not_found)?;
    Ok(Json(view(&p)))
}

async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    if !state.db().archive_provider(id).await? {
        return Err(not_found());
    }
    Ok(Json(json!({ "ok": true })))
}

async fn restore(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    if !state.db().restore_provider(id).await? {
        return Err(not_found());
    }
    let p = state.db().get_provider(id).await?.ok_or_else(not_found)?;
    Ok(Json(view(&p)))
}

pub fn not_found() -> ApiError {
    ApiError::missing("not_found_provider")
}
