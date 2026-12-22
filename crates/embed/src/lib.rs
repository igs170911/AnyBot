//! The built-in embedding model of the memory (FR-mem-10, #66): fetched the
//! first time it is needed (pinned files, checked by SHA-256 through the
//! update crate's `fetch_pinned`), then run on this computer with tract, a pure-Rust
//! ONNX runtime. Implements [`anybot_tools::Embedder`]; the server hands it to
//! the memory.

mod run;
pub mod spec;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anybot_tools::{BoxFuture, EmbedState, Embedder};

pub use run::{Loaded, unit};
pub use spec::{ModelFile, ModelSpec, Pool, bge_small_zh};

/// The folder under the data folder that holds the models.
pub const DIR: &str = "models";

/// What can go wrong getting or running the model.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Downloading or checking a file failed.
    #[error("fetch: {0}")]
    Fetch(#[from] anybot_update::Error),
    /// The files did not load or the model did not run.
    #[error("model: {0}")]
    Load(String),
    /// The model is not ready yet.
    #[error("not ready")]
    NotReady,
}

/// Result alias of this crate.
pub type Result<T> = std::result::Result<T, Error>;

/// A model in `<data>/models/<name>/`, fetched on first use.
pub struct LocalEmbedder {
    dir: PathBuf,
    spec: ModelSpec,
    state: Arc<Mutex<EmbedState>>,
    loaded: tokio::sync::OnceCell<Arc<Loaded>>,
}

impl std::fmt::Debug for LocalEmbedder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LocalEmbedder({})", self.spec.name)
    }
}

impl LocalEmbedder {
    /// The built-in model, kept under `data_dir`.
    pub fn new(data_dir: &Path) -> Self {
        Self::with_spec(data_dir, bge_small_zh())
    }

    /// The model `spec`, kept under `data_dir`.
    pub fn with_spec(data_dir: &Path, spec: ModelSpec) -> Self {
        let dir = data_dir.join(DIR).join(&spec.name);
        Self {
            dir,
            spec,
            state: Arc::new(Mutex::new(EmbedState::Missing)),
            loaded: tokio::sync::OnceCell::new(),
        }
    }

    fn set(&self, s: EmbedState) {
        if let Ok(mut g) = self.state.lock() {
            *g = s;
        }
    }

    /// Each file not there yet comes in through the one download-and-check of the
    /// update crate; a file is only ever renamed into place once its checksum
    /// matched, so one that is there with its size is the right one.
    async fn fetch(&self) -> Result<()> {
        let total: u64 = self.spec.files.iter().map(|f| f.size).sum();
        let mut before = 0u64;
        for f in &self.spec.files {
            let path = self.dir.join(&f.name);
            let have = std::fs::metadata(&path).is_ok_and(|m| m.len() == f.size);
            if !have {
                self.set(EmbedState::Fetching {
                    done: before,
                    total,
                });
                anybot_update::fetch_pinned(&f.url, &f.sha256, f.size, &self.dir, &f.name).await?;
            }
            before += f.size;
        }
        Ok(())
    }

    async fn load(&self) -> Result<Arc<Loaded>> {
        self.fetch().await?;
        let (dir, spec) = (self.dir.clone(), self.spec.clone());
        let loaded = tokio::task::spawn_blocking(move || Loaded::load(&dir, &spec))
            .await
            .map_err(|e| Error::Load(e.to_string()))??;
        Ok(Arc::new(loaded))
    }

    /// Fetch (the first time) and load; every caller waits for the same work.
    pub async fn ready(&self) -> Result<Arc<Loaded>> {
        let got = self.loaded.get_or_try_init(|| self.load()).await;
        match got {
            Ok(l) => {
                self.set(EmbedState::Ready);
                Ok(l.clone())
            }
            Err(e) => {
                self.set(EmbedState::Failed(e.to_string()));
                Err(e)
            }
        }
    }

    /// Vectors of `texts` with the loaded model, on a blocking thread.
    pub async fn vectors(&self, texts: Vec<String>, query: bool) -> Result<Vec<Vec<f32>>> {
        let loaded = self.loaded.get().cloned().ok_or(Error::NotReady)?;
        let prefix = if query {
            self.spec.query_prefix.clone()
        } else {
            String::new()
        };
        tokio::task::spawn_blocking(move || {
            texts
                .iter()
                .map(|t| loaded.embed(&format!("{prefix}{t}")))
                .collect::<Result<Vec<_>>>()
        })
        .await
        .map_err(|e| Error::Load(e.to_string()))?
    }
}

impl Embedder for LocalEmbedder {
    fn model(&self) -> &str {
        &self.spec.name
    }

    /// Short words in passing (「可以」, "ok") reached 0.44 against the notes that hold them,
    /// short questions 0.46 and up against the note that answers them (2026-12-22, the notes
    /// of the memory's exam and a hundred and forty messages).
    fn unrelated_below(&self) -> Option<f32> {
        Some(0.45)
    }

    fn state(&self) -> EmbedState {
        self.state.lock().map_or(EmbedState::Missing, |g| g.clone())
    }

    fn prepare(&self) -> BoxFuture<'_, std::result::Result<(), String>> {
        Box::pin(async move { self.ready().await.map(|_| ()).map_err(|e| e.to_string()) })
    }

    fn embed(
        &self,
        texts: Vec<String>,
        query: bool,
    ) -> BoxFuture<'_, std::result::Result<Vec<Vec<f32>>, String>> {
        Box::pin(async move { self.vectors(texts, query).await.map_err(|e| e.to_string()) })
    }
}

#[cfg(test)]
mod tests;
