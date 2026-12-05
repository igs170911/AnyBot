//! Workflows (wiki 18): the picture of cards and lines, and the engine that
//! runs it — branches at once, joins, conditions, waiting for the person,
//! and going on after a restart.

mod engine;
mod error;
mod graph;
mod hands;
#[cfg(test)]
mod test_support;
mod words;

pub use engine::{By, Flows, QUEUE_MAX};
pub use error::{Error, Invalid};
pub use graph::{Edge, Graph, Judge, Kind, Node, NodeId, Note, NoteKind, On, Port};
pub use hands::{Answer, BotAsk, BoxFuture, Fail, Hands, OutputAsk};
pub use words::HANDED_ON;
