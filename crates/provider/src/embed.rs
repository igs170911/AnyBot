//! Embeddings from a remote service (FR-mem-10): Ollama's `/api/embed` or the OpenAI-style `/embeddings`, in batches, with time limits and coded errors.

use std::time::Duration;

use reqwest::RequestBuilder;
use serde_json::{Value, json};

use crate::error::{ErrorKind, ProviderError};
use crate::http::{http_failure, transport};

/// Texts sent in one request.
const BATCH: usize = 32;
/// Opening the connection.
const CONNECT: Duration = Duration::from_secs(10);
/// A whole request, answer included.
const REQUEST: Duration = Duration::from_secs(60);

/// Which way of asking the service speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbedApi {
    /// Ollama's own `POST <host>/api/embed`.
    Ollama,
    /// OpenAI-compatible `POST <base>/embeddings`.
    OpenAi,
}

/// One remote embedding model. Cheap to clone.
#[derive(Clone)]
pub struct RemoteEmbed {
    api: EmbedApi,
    base: String,
    key: Option<String>,
    model: String,
    http: reqwest::Client,
}

impl std::fmt::Debug for RemoteEmbed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RemoteEmbed({:?} {})", self.api, self.model)
    }
}

fn bad(what: &str) -> ProviderError {
    ProviderError {
        kind: ErrorKind::Other,
        message: anybot_core::coded("embed_bad_answer", &[("what", what)]),
    }
}

impl RemoteEmbed {
    /// A client for `model` at `base_url` (the service's address as saved,
    /// e.g. `http://host:11434/v1`); `key` is sent as a bearer token if given.
    pub fn new(
        api: EmbedApi,
        base_url: &str,
        key: Option<String>,
        model: &str,
    ) -> Result<Self, ProviderError> {
        let http = reqwest::Client::builder()
            .connect_timeout(CONNECT)
            .timeout(REQUEST)
            .build()
            .map_err(|_| ProviderError::new(ErrorKind::Other))?;
        let base = base_url.trim().trim_end_matches('/');
        let base = match api {
            // Ollama's own endpoint lives beside its `/v1` compatibility layer
            EmbedApi::Ollama => base.strip_suffix("/v1").unwrap_or(base),
            EmbedApi::OpenAi => base,
        };
        Ok(Self {
            api,
            base: base.to_owned(),
            key,
            model: model.to_owned(),
            http,
        })
    }

    fn post(&self, input: &[String]) -> RequestBuilder {
        let (path, body) = match self.api {
            EmbedApi::Ollama => ("api/embed", json!({ "model": self.model, "input": input })),
            EmbedApi::OpenAi => (
                "embeddings",
                json!({ "model": self.model, "input": input, "encoding_format": "float" }),
            ),
        };
        let rb = self.http.post(format!("{}/{path}", self.base)).json(&body);
        match &self.key {
            Some(k) => rb.bearer_auth(k),
            None => rb,
        }
    }

    async fn batch(&self, input: &[String]) -> Result<Vec<Vec<f32>>, ProviderError> {
        let resp = self.post(input).send().await.map_err(|e| {
            if e.is_timeout() {
                ProviderError::new(ErrorKind::Temporary)
            } else {
                transport(&e)
            }
        })?;
        if !resp.status().is_success() {
            return Err(http_failure(resp).await.err);
        }
        let body: Value = resp.json().await.map_err(|_| bad("json"))?;
        let vecs = match self.api {
            EmbedApi::Ollama => ollama_vectors(&body),
            EmbedApi::OpenAi => openai_vectors(&body),
        }?;
        if vecs.len() != input.len() {
            return Err(bad("count"));
        }
        Ok(vecs)
    }

    /// A unit-length vector per text, in order. All of one answer must have the same, non-zero length.
    pub async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, ProviderError> {
        let mut out: Vec<Vec<f32>> = Vec::with_capacity(texts.len());
        for part in texts.chunks(BATCH) {
            out.extend(self.batch(part).await?);
        }
        let dim = out.first().map_or(0, Vec::len);
        if dim == 0 || out.iter().any(|v| v.len() != dim) {
            return Err(bad("dimension"));
        }
        Ok(out.into_iter().map(unit).collect())
    }
}

fn floats(v: &Value) -> Result<Vec<f32>, ProviderError> {
    v.as_array()
        .ok_or_else(|| bad("shape"))?
        .iter()
        .map(|x| x.as_f64().map(|f| f as f32).ok_or_else(|| bad("shape")))
        .collect()
}

fn ollama_vectors(body: &Value) -> Result<Vec<Vec<f32>>, ProviderError> {
    body["embeddings"]
        .as_array()
        .ok_or_else(|| bad("shape"))?
        .iter()
        .map(floats)
        .collect()
}

fn openai_vectors(body: &Value) -> Result<Vec<Vec<f32>>, ProviderError> {
    let mut rows: Vec<(u64, Vec<f32>)> = body["data"]
        .as_array()
        .ok_or_else(|| bad("shape"))?
        .iter()
        .enumerate()
        .map(|(i, d)| {
            Ok((
                d["index"].as_u64().unwrap_or(i as u64),
                floats(&d["embedding"])?,
            ))
        })
        .collect::<Result<_, ProviderError>>()?;
    rows.sort_by_key(|r| r.0);
    Ok(rows.into_iter().map(|r| r.1).collect())
}

fn unit(mut v: Vec<f32>) -> Vec<f32> {
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        v.iter_mut().for_each(|x| *x /= norm);
    }
    v
}

#[cfg(test)]
#[path = "embed_tests.rs"]
mod tests;
