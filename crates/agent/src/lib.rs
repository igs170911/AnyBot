//! The conversation engine: threads as event projections, prompts, and the
//! runner that streams a model's answer into the event log.

mod agent;
mod cooldown;
mod error;
mod gateway;
mod group;
mod interject;
mod manage;
mod projection;
mod prompt;
mod regenerate;
mod runner;
mod slots;
mod title;
mod tools;
mod turn;

#[cfg(test)]
mod test_support;

pub use agent::{Agent, MessagesPage};
pub use error::{Error, Result};
pub use gateway::Gateway;
pub use interject::{SendMode, SendOutcome};
pub use manage::{ForkInfo, ThreadSummary};
pub use projection::{Item, QueuedItem, Status, TurnError, project, queue_of};
pub use prompt::build_messages;
pub use slots::ThreadState;
pub use tools::{
    AllowAll, BoxFuture, Gate, GateCall, MAX_RESULT_CHARS, Tool, ToolContext, ToolOutput, Toolbox,
    Verdict, clip,
};
