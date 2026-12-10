//! The memory's embedding model chosen in the settings (FR-mem-10): the built-in one, or a model of a saved model service reached over Ollama's or the OpenAI-style embeddings API.

use std::sync::{Arc, Mutex};

use anybot_core::coded;
use anybot_provider::{EmbedApi, ErrorKind, ProviderError, RemoteEmbed};
use anybot_store::{Db, Target, Vault, ViewCtx};
use anybot_tools::{BoxFuture, EmbedState, Embedder};
use serde_json::{Value, json};

use crate::state::AppState;

#[cfg(test)]
mod tests;

const SOURCE: &str = "memory.embed.source";
const PROVIDER: &str = "memory.embed.provider";
const MODEL: &str = "memory.embed.model";

/// Which model makes the vectors, as saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// `builtin`, `ollama` or `openai`.
    pub source: String,
    /// The model service (its address and key) of a remote source; 0 for none.
    pub provider: i64,
    /// The model's name at that service.
    pub model: String,
}

impl Choice {
    /// The choice saved in the settings.
    pub async fn load(db: &Db) -> Self {
        let get = |key: &'static str| async move {
            db.get_setting(key, ViewCtx::default())
                .await
                .map_or(Value::Null, |(v, _)| v)
        };
        Self {
            source: get(SOURCE).await.as_str().unwrap_or("builtin").to_owned(),
            provider: get(PROVIDER).await.as_i64().unwrap_or(0),
            model: get(MODEL).await.as_str().unwrap_or("").to_owned(),
        }
    }

    /// Save the choice (three settings; the service's key is not among them).
    pub async fn save(&self, db: &Db) -> Result<(), anybot_store::Error> {
        for (key, v) in [
            (SOURCE, json!(self.source)),
            (PROVIDER, json!(self.provider)),
            (MODEL, json!(self.model)),
        ] {
            db.set_setting(key, Target::System, v, "memory").await?;
        }
        Ok(())
    }

    /// Why this choice cannot be used, as the code of an error; `None` when it can.
    pub async fn problem(&self, db: &Db) -> Option<&'static str> {
        self.api()?;
        if self.provider <= 0 || self.model.trim().is_empty() {
            return Some("embed_need_provider");
        }
        match db.get_provider(self.provider).await {
            Ok(Some(p)) if p.mode == "api" && p.protocol == "openai" => None,
            Ok(Some(_)) => Some("embed_provider_kind"),
            _ => Some("embed_provider_gone"),
        }
    }

    /// The way of asking of a remote source.
    pub fn api(&self) -> Option<EmbedApi> {
        match self.source.as_str() {
            "ollama" => Some(EmbedApi::Ollama),
            "openai" => Some(EmbedApi::OpenAi),
            _ => None,
        }
    }

    /// The name stored next to every vector this choice makes: vectors of two names are never compared.
    pub fn name(&self) -> String {
        format!("{}:{}", self.source, self.model)
    }
}

/// Start using `choice` for the memory's vectors: the ones of another model are made again in the
/// background (text search keeps working meanwhile, see `Semantic::set_embedder`).
pub fn apply(state: &AppState, choice: &Choice) {
    let emb: Arc<dyn Embedder> = match ServiceEmbedder::of(state.db(), state.vault(), choice) {
        Some(e) => e,
        None => state.builtin_embedder(),
    };
    state.meaning().set_embedder(emb);
}

/// [`apply`] with what the settings say (at start).
pub async fn apply_saved(state: &AppState) {
    apply(state, &Choice::load(state.db()).await);
}

/// A model of a saved model service. The key is revealed only for the call.
pub struct ServiceEmbedder {
    db: Db,
    vault: Vault,
    api: EmbedApi,
    provider: i64,
    remote_model: String,
    name: String,
    state: Mutex<EmbedState>,
}

impl std::fmt::Debug for ServiceEmbedder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ServiceEmbedder({})", self.name)
    }
}

impl ServiceEmbedder {
    /// The remote model of `choice`; `None` for the built-in source.
    pub fn of(db: &Db, vault: &Vault, choice: &Choice) -> Option<Arc<Self>> {
        Some(Arc::new(Self {
            db: db.clone(),
            vault: vault.clone(),
            api: choice.api()?,
            provider: choice.provider,
            remote_model: choice.model.clone(),
            name: choice.name(),
            state: Mutex::new(EmbedState::Missing),
        }))
    }

    fn set(&self, s: EmbedState) {
        if let Ok(mut g) = self.state.lock() {
            *g = s;
        }
    }

    async fn client(&self) -> Result<RemoteEmbed, ProviderError> {
        let gone = || ProviderError {
            kind: ErrorKind::Unreachable,
            message: coded("embed_provider_gone", &[]),
        };
        let p = self
            .db
            .get_provider(self.provider)
            .await
            .map_err(|_| ProviderError::new(ErrorKind::Other))?
            .ok_or_else(gone)?;
        if p.mode != "api" || p.protocol != "openai" {
            return Err(ProviderError {
                kind: ErrorKind::Unsupported,
                message: coded("embed_provider_kind", &[]),
            });
        }
        let key = match p.key_secret_id {
            Some(id) => self
                .vault
                .reveal_for_request(&self.db, id)
                .await
                .map_err(|e| ProviderError {
                    kind: ErrorKind::AuthInvalid,
                    message: e.to_string(),
                })?,
            None => None,
        };
        RemoteEmbed::new(self.api, &p.base_url, key, &self.remote_model)
    }

    /// Texts to vectors, with the state following the outcome; the error is a coded string.
    pub async fn run(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, ProviderError> {
        let out = match self.client().await {
            Ok(c) => c.embed(texts).await,
            Err(e) => Err(e),
        };
        match &out {
            Ok(_) => self.set(EmbedState::Ready),
            Err(e) => self.set(EmbedState::Failed(e.message.clone())),
        }
        out
    }
}

impl Embedder for ServiceEmbedder {
    fn model(&self) -> &str {
        &self.name
    }

    fn state(&self) -> EmbedState {
        self.state.lock().map_or(EmbedState::Missing, |g| g.clone())
    }

    fn prepare(&self) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async move {
            self.run(&["ok".to_owned()])
                .await
                .map(|_| ())
                .map_err(|e| e.message)
        })
    }

    fn embed(
        &self,
        texts: Vec<String>,
        _query: bool,
    ) -> BoxFuture<'_, Result<Vec<Vec<f32>>, String>> {
        Box::pin(async move { self.run(&texts).await.map_err(|e| e.message) })
    }
}
