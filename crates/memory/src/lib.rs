//! The memory of a Bot: notes cut into chunks, found by full-text search, and the four tools
//! the Bot uses (`recall`, `remember`, `update_note`, `forget`).

pub mod always;
pub mod chunk;
pub mod context;
pub mod curate;
pub mod diff;
pub mod notes;
pub mod relevant;
pub mod search;
pub mod semantic;
pub mod similar;
pub mod suggest;
pub mod text;
mod tools;
pub mod words;

pub use tools::{Memory, now_ms};
