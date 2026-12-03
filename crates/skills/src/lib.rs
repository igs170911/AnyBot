//! Skills (wiki 91): the library kept in the database, the built-in eight,
//! the `use_skill` tool, the list in the prompt and the checks every skill
//! passes before it is stored.
//!
//! * [`pack`] checks the files of a skill (limits, paths) before anything is kept.
//! * [`cache`] puts a skill's files on disk when a script or an attachment is needed.
//! * [`SkillsContext`] gives the agent section ③ of the prompt.
//! * [`UseSkill`] is the tool.

mod args;
mod builtin;
pub mod cache;
mod error;
pub mod format;
mod index;
pub mod pack;
mod tool;
pub mod trust;
mod words;

pub use args::{substitute, words_of};
pub use builtin::{KEYS as BUILTIN_KEYS, seed};
pub use error::{Error, Result};
pub use index::{
    MAX_INDEX_TOKENS, SkillsContext, SlashEntry, index_of, offered, slash_entries, tokens_of,
};
pub use tool::{MAX_FILE_BYTES, UseSkill};
