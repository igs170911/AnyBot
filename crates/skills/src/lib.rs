//! Skills (wiki 91): the library kept in the database, the built-in eight,
//! the `use_skill` tool, the list in the prompt and the checks every skill
//! passes before it is stored.
//!
//! * [`pack`] checks the files of a skill (limits, paths) before anything is kept.
//! * [`cache`] puts a skill's files on disk when a script or an attachment is needed.
//! * [`SkillsContext`] gives the agent section ③ of the prompt.
//! * [`UseSkill`] is the tool.
//! * [`pending`] holds every skill that came in until the user confirms the card;
//!   [`upload`], [`github`] and [`market`] are the ways in.
//! * [`Learner`] looks back at a finished job and offers what worked as a skill.

#[cfg(test)]
mod anthropic_tests;
mod args;
mod builtin;
pub mod cache;
pub mod diff;
mod error;
#[cfg(any(test, feature = "test-support"))]
pub mod fake;
pub mod format;
pub mod github;
mod index;
pub mod learn;
pub mod library;
pub mod market;
pub mod pack;
pub mod pending;
#[cfg(test)]
mod pending_bots_tests;
pub mod remote;
mod save;
pub mod show;
mod tool;
pub mod trust;
pub mod upload;
mod words;

pub use args::{substitute, words_of};
pub use builtin::{KEYS as BUILTIN_KEYS, seed};
pub use error::{Error, Result};
pub use index::{
    MAX_INDEX_TOKENS, SkillsContext, SlashEntry, index_of, is_manual, offered, show_in_slash,
    slash_entries, slash_visibility, tokens_of,
};
pub use learn::Learner;
pub use remote::Remote;
pub use save::{SaveSkill, skill_md};
pub use tool::{MAX_FILE_BYTES, UseSkill};
