//! `/api/providers`: the model services, and testing a connection.

mod agent;
mod installed;
#[cfg(test)]
mod tests;
mod usage;

use anybot_provider::{AcpPool, Backoff, ErrorKind, Locality, ProviderError, Service, Timeouts};
use anybot_store::{Db, NewProvider, Provider, Vault, ViewCtx};
use axum::extract::{Path, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/providers", get(list).post(create))
        .route("/providers/templates", get(templates))
        .route("/providers/test", post(test_address))
        .route("/providers/{id}", put(update).delete(remove))
        .route("/providers/{id}/test", post(test_saved))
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

fn openai() -> String {
    "openai".to_owned()
}

fn api_mode() -> String {
    "api".to_owned()
}

#[derive(Deserialize)]
struct AddressBody {
    base_url: String,
    #[serde(default = "openai")]
    protocol: String,
    key: Option<String>,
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
        "test_message": p.test_message,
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
        return Err(ApiError::bad_request("名稱要 1 到 60 個字"));
    }
    if !matches!(body.protocol.as_str(), "openai" | "anthropic") {
        return Err(ApiError::bad_request("不認得的協定"));
    }
    let base_url = anybot_provider::normalize_base_url(&body.base_url)
        .ok_or_else(|| ApiError::bad_request("網址要是 http:// 或 https:// 開頭的完整網址"))?;
    Ok((NewProvider::api(name, body.protocol, base_url), change))
}

/// The fields of an external agent: no address, no key, a known kind. An
/// empty name means the kind's own name.
fn checked_agent(body: Body, change: KeyChange) -> Result<(NewProvider, KeyChange), ApiError> {
    if !matches!(change, KeyChange::Keep) {
        return Err(ApiError::bad_request(
            "外接 Agent 用你在主機上的登入，不需要金鑰",
        ));
    }
    let kind = body
        .agent_kind
        .as_deref()
        .and_then(anybot_core::agent_kind)
        .ok_or_else(|| ApiError::bad_request("不認得這種外接 Agent"))?;
    let name = match body.name.trim() {
        "" => kind.name.to_owned(),
        n if n.chars().count() <= 60 => n.to_owned(),
        _ => return Err(ApiError::bad_request("名稱要 1 到 60 個字")),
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
        return Err(ApiError::bad_request(
            "不能把一般服務改成外接 Agent，或反過來",
        ));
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
    if !state.db().delete_provider(id).await? {
        return Err(not_found());
    }
    Ok(Json(json!({ "ok": true })))
}

pub fn not_found() -> ApiError {
    ApiError::new(axum::http::StatusCode::NOT_FOUND, "找不到這個服務")
}

/// Only prefill name, address and protocol; the user can change all of it.
async fn templates() -> Json<Value> {
    let programs: Vec<&str> = anybot_core::AGENTS.iter().map(|a| a.program).collect();
    let installed =
        installed::flags(&programs, |n| async move { installed::on_path(&n).await }).await;
    let t = |name: &str, base_url: &str, protocol: &str| json!({ "name": name, "base_url": base_url, "protocol": protocol });
    Json(json!({ "templates": [
        t("OpenAI", "https://api.openai.com/v1", "openai"),
        t("Claude", "https://api.anthropic.com", "anthropic"),
        t("xAI", "https://api.x.ai/v1", "openai"),
        t("Gemini", "https://generativelanguage.googleapis.com/v1beta/openai", "openai"),
        t("OpenRouter", "https://openrouter.ai/api/v1", "openai"),
        t("Ollama", "http://<host>:11434/v1", "openai"),
        t("自訂", "", "openai"),
    ], "agents": anybot_core::AGENTS.iter().zip(installed).map(|(a, installed)| json!({
        "kind": a.id, "name": a.name, "command": a.command,
        "program": a.program, "login": a.login, "downloads": a.downloads, "installed": installed,
    })).collect::<Vec<_>>() }))
}

/// The time limits from the settings.
pub async fn timeouts(state: &AppState) -> Result<Timeouts, ApiError> {
    Ok(timeouts_of(state.db()).await?)
}

/// The time limits from the settings in `db`.
pub async fn timeouts_of(db: &Db) -> Result<Timeouts, anybot_store::Error> {
    let mut values = Vec::new();
    for key in [
        anybot_provider::CONNECT_KEY,
        anybot_provider::FIRST_TOKEN_KEY,
        anybot_provider::IDLE_KEY,
    ] {
        let (v, _) = db.get_setting(key, ViewCtx::default()).await?;
        values.push((key, v));
    }
    Ok(Timeouts::from_lookup(|k| {
        values
            .iter()
            .find(|(key, _)| *key == k)
            .map(|(_, v)| v.clone())
    }))
}

/// A client for the service at `base_url`, sending `key` (if any) to that
/// address only.
pub async fn client(
    state: &AppState,
    protocol: &str,
    base_url: &str,
    key: Option<String>,
) -> Result<Service, ProviderError> {
    let t = timeouts(state)
        .await
        .map_err(|_| ProviderError::new(ErrorKind::Other))?;
    Service::new(protocol, base_url, key, t, state.backoff())
}

/// A client for a saved service, with its key decrypted just for this call.
pub async fn saved_client(state: &AppState, p: &Provider) -> Result<Service, ProviderError> {
    saved_client_of(state.db(), state.vault(), state.backoff(), state.acp(), p).await
}

/// [`saved_client`] without the whole state.
pub async fn saved_client_of(
    db: &Db,
    vault: &Vault,
    backoff: Backoff,
    acp: &AcpPool,
    p: &Provider,
) -> Result<Service, ProviderError> {
    if p.mode == "agent" {
        return agent::client(db, acp, p).await.map(Service::Acp);
    }
    let key = match p.key_secret_id {
        Some(id) => vault
            .reveal_for_request(db, id)
            .await
            .map_err(|e| ProviderError {
                kind: ErrorKind::AuthInvalid,
                message: e.to_string(),
            })?,
        None => None,
    };
    let t = timeouts_of(db)
        .await
        .map_err(|_| ProviderError::new(ErrorKind::Other))?;
    Service::new(&p.protocol, &p.base_url, key, t, backoff)
}

fn outcome(r: Result<Vec<String>, ProviderError>) -> Value {
    match r {
        Ok(models) => json!({ "ok": true, "models": models }),
        Err(e) => json!({ "ok": false, "error": { "kind": e.kind, "message": e.message } }),
    }
}

/// Try an address that is not saved yet; stores nothing.
async fn test_address(
    State(state): State<AppState>,
    Json(body): Json<AddressBody>,
) -> Result<Json<Value>, ApiError> {
    let base = anybot_provider::normalize_base_url(&body.base_url)
        .ok_or_else(|| ApiError::bad_request("網址要是 http:// 或 https:// 開頭的完整網址"))?;
    let result = match client(
        &state,
        &body.protocol,
        &base,
        body.key.filter(|k| !k.trim().is_empty()),
    )
    .await
    {
        Ok(c) => c.list_models().await,
        Err(e) => Err(e),
    };
    Ok(Json(outcome(result)))
}

/// Fetch the models of a saved service and remember them.
async fn test_saved(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let p = state.db().get_provider(id).await?.ok_or_else(not_found)?;
    if p.mode == "agent" {
        return agent::test(&state, &p).await;
    }
    let result = match saved_client(&state, &p).await {
        Ok(c) => c.list_models().await,
        Err(e) => Err(e),
    };
    let why = result.as_ref().err().map(|e| e.message.clone());
    if let Some(why) = &why {
        eprintln!("測試服務失敗：{}：{}", p.name, anybot_provider::scrub(why));
    }
    state
        .db()
        .record_provider_test(id, result.as_ref().ok().cloned(), why.as_deref())
        .await?;
    Ok(Json(outcome(result)))
}
