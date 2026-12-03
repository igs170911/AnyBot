//! The memory of a Bot: notes cut into chunks, found by full-text search, and the four tools
//! the Bot uses (`recall`, `remember`, `update_note`, `forget`).

pub mod chunk;
pub mod notes;
pub mod search;
pub mod text;
mod tools;
pub mod words;

pub use tools::Memory;
