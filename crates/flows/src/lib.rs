//! Workflows (wiki 18): the picture of cards and lines, and the engine that
//! runs it — branches at once, joins, conditions, waiting for the person,
//! and going on after a restart.

mod error;
mod graph;

pub use error::Invalid;
pub use graph::{Edge, Graph, Judge, Kind, Node, NodeId, Note, NoteKind, On, Port};
