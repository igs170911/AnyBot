//! One model service, whichever protocol it speaks.

use tokio::sync::mpsc;

use crate::error::{ErrorKind, ProviderError};
use crate::retry::Backoff;
use crate::timeouts::Timeouts;
use crate::types::{Event, Request};
use crate::{Acp, Anthropic, Credit, OpenAi};

/// A client for a service, chosen by protocol name.
#[derive(Debug, Clone)]
pub enum Service {
    /// `openai`: chat completions.
    OpenAi(OpenAi),
    /// `anthropic`: the Messages API.
    Anthropic(Anthropic),
    /// `acp`: an external agent started as a program.
    Acp(Acp),
}

impl Service {
    /// A client for `protocol` at `base_url`. The key, if any, goes only
    /// into the headers of requests to this one address.
    pub fn new(
        protocol: &str,
        base_url: &str,
        key: Option<String>,
        timeouts: Timeouts,
        backoff: Backoff,
    ) -> Result<Self, ProviderError> {
        match protocol {
            "openai" => OpenAi::new(base_url, key, timeouts, backoff).map(Self::OpenAi),
            "anthropic" => Anthropic::new(base_url, key, timeouts, backoff).map(Self::Anthropic),
            _ => Err(ProviderError::new(ErrorKind::Unsupported)),
        }
    }

    /// Ask the model; see [`OpenAi::chat`].
    pub fn chat(&self, req: &Request) -> mpsc::Receiver<Event> {
        match self {
            Self::OpenAi(c) => c.chat(req),
            Self::Anthropic(c) => c.chat(req),
            Self::Acp(c) => c.chat(req),
        }
    }

    /// The model ids the service offers.
    pub async fn list_models(&self) -> Result<Vec<String>, ProviderError> {
        match self {
            Self::OpenAi(c) => c.list_models().await,
            Self::Anthropic(c) => c.list_models().await,
            Self::Acp(c) => c.list_models().await,
        }
    }

    /// The credit left (OpenRouter only; other services have no such call).
    pub async fn credit(&self) -> Result<Credit, ProviderError> {
        match self {
            Self::OpenAi(c) => c.credit().await,
            _ => Err(ProviderError::new(ErrorKind::Unsupported)),
        }
    }
}
