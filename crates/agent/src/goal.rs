//! /plan, /goal and /check as the engine keeps them (not only words the model may ignore): which kind of turn
//! this is, what the work notes say about the goal, and the pure parts of the goal's check.
//!
//! How a turn knows: it reads the person's latest message when it starts ([`mode::mode_of`]). `/plan …` or a
//! message that starts with 「計畫要改」 is planning: only calls that look run. 「照這個計畫做」 approves: the
//! plan's 「計畫目標：」 item becomes 「目標：」 and the turn works to it. `/check` runs the check at its end.

pub(crate) mod bail;
pub(crate) mod digest;
pub(crate) mod mode;
pub(crate) mod notes;
pub(crate) mod verdict;

#[cfg(test)]
mod notes_props_tests;
