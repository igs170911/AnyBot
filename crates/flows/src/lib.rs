//! Workflows (wiki 18): the picture of cards and lines, and the engine that
//! runs it — branches at once, joins, conditions, waiting for the person,
//! and going on after a restart.

mod engine;
mod error;
mod graph;
mod hands;
mod schedule;
#[cfg(test)]
mod test_support;
mod timer;
mod tool;
mod tool_words;
mod words;

pub use engine::{By, Flows, QUEUE_MAX};
pub use error::{Error, Invalid};
pub use graph::{Edge, Graph, Judge, Kind, Node, NodeId, Note, NoteKind, On, Port};
pub use hands::{Answer, BotAsk, BoxFuture, Fail, Hands, OutputAsk};
pub use schedule::{Day, Freq, MIN_MINUTES, Missed, Nth, Rule, Times, Zone};
pub use timer::{Clock, KIND as JOB_KIND, LATE, SystemClock, Timer};
pub use tool::WorkflowTool;
pub use words::{HANDED_ON, hook_input};
