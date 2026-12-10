//! `/api/memory/embedder`: which model makes the memory's vectors, and a test of one (FR-mem-10).

use std::time::Instant;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::memory_embed::{Choice, ServiceEmbedder};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/memory/embedder", get(read).put(write))
        .route("/memory/embedder/test", post(test))
}

/// The saved choice, how far the vectors are, and which model made the ones stored.
async fn read(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let c = Choice::load(state.db()).await;
    let vectors: Vec<Value> = state
        .db()
        .memory_vector_models()
        .await?
        .into_iter()
        .map(|(model, count)| json!({"model": model, "count": count}))
        .collect();
    Ok(Json(json!({
        "source": c.source, "provider": c.provider, "model": c.model,
        "meaning": crate::api::memory_probe::meaning_json(state.meaning()),
        "using": state.meaning().embedder().model(),
        "vectors": vectors,
    })))
}

/// Change the model: refused when it cannot work; otherwise saved, and the vectors made again in the background.
async fn write(
    State(state): State<AppState>,
    Json(b): Json<Body>,
) -> Result<Json<Value>, ApiError> {
    let choice = b.choice()?;
    if let Some(code) = choice.problem(state.db()).await {
        return Err(ApiError::bad(code));
    }
    choice.save(state.db()).await?;
    crate::memory_embed::apply(&state, &choice);
    read(State(state)).await
}

/// A choice as the page sends it.
#[derive(Deserialize)]
pub(super) struct Body {
    source: String,
    #[serde(default)]
    provider: i64,
    #[serde(default)]
    model: String,
}

impl Body {
    pub(super) fn choice(self) -> Result<Choice, ApiError> {
        if !["builtin", "ollama", "openai"].contains(&self.source.as_str()) {
            return Err(ApiError::bad("setting_option"));
        }
        Ok(Choice {
            source: self.source,
            provider: self.provider,
            model: self.model.trim().to_owned(),
        })
    }
}

/// One sample text through the model: how long it took and how many numbers a vector has.
async fn test(State(state): State<AppState>, Json(b): Json<Body>) -> Result<Json<Value>, ApiError> {
    let choice = b.choice()?;
    let Some(emb) = ServiceEmbedder::of(state.db(), state.vault(), &choice) else {
        return Err(ApiError::bad("embed_builtin_no_test"));
    };
    if let Some(code) = choice.problem(state.db()).await {
        return Err(ApiError::coded(StatusCode::BAD_REQUEST, code));
    }
    let start = Instant::now();
    Ok(Json(match emb.run(&["AnyBot".to_owned()]).await {
        Ok(v) => json!({
            "ok": true,
            "dim": v.first().map_or(0, Vec::len),
            "ms": u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX),
        }),
        Err(e) => json!({"ok": false, "kind": e.kind.name(), "error": e.message}),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(source: &str, model: &str) -> Body {
        Body {
            source: source.into(),
            provider: 3,
            model: model.into(),
        }
    }

    // FR-mem-10
    #[test]
    fn only_the_three_sources_are_taken_and_the_model_name_is_trimmed() {
        for s in ["builtin", "ollama", "openai"] {
            assert!(body(s, " m ").choice().is_ok());
        }
        assert_eq!(body("ollama", " bge-m3 ").choice().unwrap().model, "bge-m3");
        assert!(body("cloud", "m").choice().is_err());
    }
}
