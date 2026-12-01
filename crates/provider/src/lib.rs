//! Talking to model services: one request type, one stream of events.

mod error;
mod locality;
mod openai;
mod retry;
mod sse;
mod timeouts;
mod types;

#[cfg(test)]
mod fake;
#[cfg(test)]
mod openai_tests;

pub use error::{ErrorKind, ProviderError};
pub use locality::{Locality, locality, normalize_base_url};
pub use openai::OpenAi;
pub use retry::{Backoff, MAX_RETRIES};
pub use timeouts::{CONNECT_KEY, FIRST_TOKEN_KEY, IDLE_KEY, Timeouts};
pub use types::{DoneReason, Event, Message, Part, Request, Role, Thinking, Tool, Usage};
