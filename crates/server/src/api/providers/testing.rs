//! `POST /api/providers/test` and `/:id/test`: try a connection and list its models.

use anybot_provider::ProviderError;
use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::{Value, json};

use super::clients::{client, saved_client};
use super::{agent, not_found, openai};
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Deserialize)]
pub(super) struct AddressBody {
    base_url: String,
    #[serde(default = "openai")]
    protocol: String,
    key: Option<String>,
}

fn outcome(r: Result<Vec<String>, ProviderError>) -> Value {
    match r {
        Ok(models) => json!({ "ok": true, "models": models }),
        Err(e) => json!({ "ok": false, "error": { "kind": e.kind, "message": e.message } }),
    }
}

/// Try an address that is not saved yet; stores nothing.
pub(super) async fn test_address(
    State(state): State<AppState>,
    Json(body): Json<AddressBody>,
) -> Result<Json<Value>, ApiError> {
    let base = anybot_provider::normalize_base_url(&body.base_url)
        .ok_or_else(|| ApiError::bad("bad_url"))?;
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
pub(super) async fn test_saved(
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
        eprintln!(
            "service test failed: {}: {}",
            p.name,
            anybot_provider::scrub(why)
        );
    }
    state
        .db()
        .record_provider_test(id, result.as_ref().ok().cloned(), why.as_deref())
        .await?;
    Ok(Json(outcome(result)))
}
