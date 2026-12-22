//! Turning text into vectors for the memory's search by meaning (FR-mem-10), without knowing the model.

use crate::BoxFuture;

/// How far the model is from being usable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmbedState {
    /// Not fetched yet; the first use fetches it.
    Missing,
    /// Being downloaded: bytes so far and in all.
    Fetching {
        /// Bytes received.
        done: u64,
        /// Bytes in all.
        total: u64,
    },
    /// Ready to turn text into vectors.
    Ready,
    /// Could not be fetched or loaded; the reason (in English, for the log).
    Failed(String),
}

/// A model that turns texts into unit-length vectors. Vectors of two models are
/// never compared: [`Embedder::model`] names the one they came from.
pub trait Embedder: Send + Sync + std::fmt::Debug {
    /// The model's name; stored next to every vector it made.
    fn model(&self) -> &str;

    /// The cosine that a question and a text with nothing in common stay under, when it was
    /// measured for this model; every model has its own scale, so there is no default.
    fn unrelated_below(&self) -> Option<f32> {
        None
    }

    /// Where the model is: missing, coming in, ready or failed.
    fn state(&self) -> EmbedState;

    /// Make the model ready (fetch it the first time, then load it). Returns
    /// when it is ready, or why it is not.
    fn prepare(&self) -> BoxFuture<'_, Result<(), String>>;

    /// One vector per text, in order. `query`: the texts are questions to look
    /// for, not passages to be found (some models write the two differently).
    fn embed(
        &self,
        texts: Vec<String>,
        query: bool,
    ) -> BoxFuture<'_, Result<Vec<Vec<f32>>, String>>;
}

/// No model: nothing is ever ready, so the memory searches by words only.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoEmbedder;

impl Embedder for NoEmbedder {
    fn model(&self) -> &'static str {
        ""
    }

    fn state(&self) -> EmbedState {
        EmbedState::Missing
    }

    fn prepare(&self) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async { Err("no model".to_owned()) })
    }

    fn embed(
        &self,
        _texts: Vec<String>,
        _query: bool,
    ) -> BoxFuture<'_, Result<Vec<Vec<f32>>, String>> {
        Box::pin(async { Err("no model".to_owned()) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-mem-10
    #[tokio::test]
    async fn without_a_model_nothing_is_ready() {
        let e = NoEmbedder;
        assert_eq!(e.state(), EmbedState::Missing);
        assert!(e.model().is_empty());
        assert!(e.prepare().await.is_err());
        assert!(e.embed(vec!["x".into()], true).await.is_err());
    }
}
