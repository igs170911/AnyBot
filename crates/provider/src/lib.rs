//! Talking to model services: one request type, one stream of events.

mod acp;
mod anthropic;
mod base64;
mod embed;
mod error;
mod http;
mod lines;
mod locality;
mod openai;
mod opencode;
mod retry;
mod service;
mod timeouts;
mod types;
mod words;

#[cfg(test)]
mod test_support;

#[cfg(feature = "test-support")]
pub mod husky;

pub use acp::{
    Acp, AcpPool, Acting, AgentCommand, AgentSpec, DEFAULT_MODEL, Failure, FileEdit, HostCall,
    HostLink, Level, PermissionAsk, Plan, PlanRow, Probe, ToolImage, ToolReply, is_own_tool,
};
pub use anthropic::Anthropic;
pub use embed::{EmbedApi, RemoteEmbed};
pub use error::{ErrorKind, ProviderError, scrub};
pub use locality::{Locality, locality, normalize_base_url};
pub use openai::{Credit, OpenAi};
pub use retry::{Backoff, MAX_RETRIES};
pub use service::Service;
pub use timeouts::Timeouts;
pub use types::{
    DoneReason, Event, Message, OUTPUT_CAP, Part, Request, Role, Thinking, Tool, Usage, output_cap,
};
pub use words::CHECK_PROMPT;
