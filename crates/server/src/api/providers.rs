//! `/api/providers`: the model services, and testing a connection.

#[cfg(test)]
mod tests;

use anybot_provider::{ErrorKind, Locality, OpenAi, ProviderError, Timeouts};
use anybot_store::{NewProvider, Provider, ViewCtx};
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
}

#[derive(Deserialize)]
struct Body {
    name: String,
    #[serde(default = "openai")]
    protocol: String,
    base_url: String,
    key: Option<String>,
}

fn openai() -> String {
    "openai".to_owned()
}

#[derive(Deserialize)]
struct AddressBody {
    base_url: String,
    #[serde(default = "openai")]
    protocol: String,
}

fn view(p: &Provider) -> Value {
    let locality = match anybot_provider::locality(&p.base_url) {
        Locality::Local => "local",
        Locality::Lan => "lan",
        Locality::Cloud => "cloud",
    };
    json!({
        "id": p.id,
        "name": p.name,
        "protocol": p.protocol,
        "base_url": p.base_url,
        "locality": locality,
        "models": p.models,
        "model_count": p.models.len(),
        "last_test_ok": p.last_test_ok,
        "has_key": p.key_secret_id.is_some(),
    })
}

/// Check the fields of a request body; keys are not supported yet.
fn checked(body: Body) -> Result<NewProvider, ApiError> {
    if body.key.as_deref().is_some_and(|k| !k.is_empty()) {
        return Err(ApiError::bad_request("目前只支援不需要金鑰的服務"));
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
    Ok(NewProvider {
        name,
        protocol: body.protocol,
        base_url,
    })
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
    let p = state.db().add_provider(checked(body)?).await?;
    Ok(Json(view(&p)))
}

async fn update(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<Body>,
) -> Result<Json<Value>, ApiError> {
    if !state.db().update_provider(id, checked(body)?).await? {
        return Err(not_found());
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
    let t = |name: &str, base_url: &str, protocol: &str| json!({ "name": name, "base_url": base_url, "protocol": protocol });
    Json(json!({ "templates": [
        t("OpenAI", "https://api.openai.com/v1", "openai"),
        t("Claude", "https://api.anthropic.com/v1", "anthropic"),
        t("xAI", "https://api.x.ai/v1", "openai"),
        t("Gemini", "https://generativelanguage.googleapis.com/v1beta/openai", "openai"),
        t("OpenRouter", "https://openrouter.ai/api/v1", "openai"),
        t("Ollama", "http://<host>:11434/v1", "openai"),
        t("自訂", "", "openai"),
    ]}))
}

/// The time limits from the settings.
pub async fn timeouts(state: &AppState) -> Result<Timeouts, ApiError> {
    let mut values = Vec::new();
    for key in [
        anybot_provider::CONNECT_KEY,
        anybot_provider::FIRST_TOKEN_KEY,
        anybot_provider::IDLE_KEY,
    ] {
        let (v, _) = state.db().get_setting(key, ViewCtx::default()).await?;
        values.push((key, v));
    }
    Ok(Timeouts::from_lookup(|k| {
        values
            .iter()
            .find(|(key, _)| *key == k)
            .map(|(_, v)| v.clone())
    }))
}

/// A client for the service at `base_url`, or the reason there is none.
pub async fn client(
    state: &AppState,
    protocol: &str,
    base_url: &str,
) -> Result<OpenAi, ProviderError> {
    if protocol != "openai" {
        return Err(ProviderError {
            kind: ErrorKind::Unsupported,
            message: "Claude 協定還沒支援".to_owned(),
        });
    }
    let t = timeouts(state)
        .await
        .map_err(|_| ProviderError::new(ErrorKind::Other))?;
    OpenAi::new(base_url, None, t, state.backoff())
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
    let result = match client(&state, &body.protocol, &base).await {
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
    let result = match client(&state, &p.protocol, &p.base_url).await {
        Ok(c) => c.list_models().await,
        Err(e) => Err(e),
    };
    state
        .db()
        .record_provider_test(id, result.as_ref().ok().cloned())
        .await?;
    Ok(Json(outcome(result)))
}
