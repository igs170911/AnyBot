//! The conversation engine: threads as event projections, prompts, and the
//! runner that streams a model's answer into the event log.

mod agent;
mod answer;
mod aside;
mod aside_words;
mod ask;
mod code_words;
mod control;
mod cooldown;
mod delegate;
mod error;
mod follow;
mod gateway;
mod goal;
mod goal_words;
mod group;
mod interject;
mod jobs;
mod looping;
mod manage;
mod meter;
mod pause;
#[cfg(test)]
mod perf_tests;
mod project;
mod projection;
mod prompt;
mod prompt_blobs;
mod regenerate;
mod runner;
mod slots;
mod summary_words;
mod title;
mod turn;
mod types_ts;
mod verify_words;
mod words;

#[cfg(test)]
mod test_support;

pub use agent::{Agent, Decision, MessagesPage};
pub use answer::TurnEnd;
pub use aside::Exchange;
pub use ask::GatewayAsk;
pub use control::{ContextInfo, RESUME_WITHIN_MS};
pub use error::{Error, Result};
pub use gateway::Gateway;
pub use interject::{SendMode, SendOpts, SendOutcome};
pub use manage::{ForkInfo, ThreadSummary};
pub use projection::{
    AskedBy, Card, Item, LoopView, QueuedItem, ResumeTool, Status, StepItem, TurnError, project,
    queue_of,
};
pub use prompt::build_messages;
pub use slots::ThreadState;
pub use types_ts::api_ts;
