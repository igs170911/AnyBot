//! The conversation engine: threads as event projections, prompts, and the
//! runner that streams a model's answer into the event log.

mod agent;
mod control;
mod cooldown;
mod error;
mod gateway;
mod group;
mod interject;
mod looping;
mod manage;
mod projection;
mod prompt;
mod regenerate;
mod runner;
mod slots;
mod title;
mod turn;
mod words;

// Temporary: the old paths of what moved to `anybot-tools` (removed in M2.5-1.5).
pub(crate) use anybot_tools as tools;

#[cfg(test)]
mod test_support;

pub use agent::{Agent, Decision, MessagesPage};
pub use anybot_tools::Closed;
pub use anybot_tools::{
    AllowAll, BoxFuture, Gate, GateCall, MAX_RESULT_CHARS, Tool, ToolContext, ToolOutput, Toolbox,
    Verdict, clip,
};
pub use control::ContextInfo;
pub use error::{Error, Result};
pub use gateway::Gateway;
pub use interject::{SendMode, SendOutcome};
pub use manage::{ForkInfo, ThreadSummary};
pub use projection::{
    Card, Item, LoopView, QueuedItem, ResumeTool, Status, StepItem, TurnError, project, queue_of,
};
pub use prompt::build_messages;
pub use slots::ThreadState;
