//! Talking to model services: one request type, one stream of events.

mod error;
mod timeouts;
mod types;

pub use error::{ErrorKind, ProviderError};
pub use timeouts::{CONNECT_KEY, FIRST_TOKEN_KEY, IDLE_KEY, Timeouts};
pub use types::{DoneReason, Event, Message, Part, Request, Role, Thinking, Tool, Usage};
