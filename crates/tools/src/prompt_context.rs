//! What the server adds to a Bot's prompt that the agent does not own: the
//! skill list (③) and the memory (④) of FR-loop-1.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::BoxFuture;

/// One chunk of memory as the model reads it: `head`, then `body` on its own lines.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    /// What it is, without how old it is: with the same `id` and `body` it says nothing new,
    /// and is not told again while the model still sees it.
    pub id: String,
    /// The line above it (title, numbers, date and age).
    pub head: String,
    /// The text.
    pub body: String,
}

impl Piece {
    /// The words the model reads.
    pub fn text(&self) -> String {
        format!("{}\n{}", self.head, self.body)
    }
}

/// What was found in memory for one message: the chunks the model reads, and one
/// record per chunk (note, chunk, why it was found) for the chat to show.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Carried {
    /// The chunks for the prompt, best first; empty when nothing was near enough.
    pub pieces: Vec<Piece>,
    /// One JSON object per chunk, best first.
    pub items: Vec<Value>,
}

impl Carried {
    /// All of it as the model reads it when it has seen none of it.
    pub fn text(&self) -> String {
        join(&self.pieces)
    }
}

/// `pieces` as one text, a blank line between them.
pub fn join<'a>(pieces: impl IntoIterator<Item = &'a Piece>) -> String {
    let texts: Vec<String> = pieces.into_iter().map(Piece::text).collect();
    texts.join("\n\n")
}

/// In [`PromptContext::skills_index`], the line that starts the skills only a
/// person's `/name` calls: the lines after it are not shown to the model, but
/// the agent still knows those names when a message starts with `/name`.
pub const MANUAL_MARK: &str = "\u{1f}manual";

/// The skill list split into what the model is shown and the names of the
/// manual skills (the lines after [`MANUAL_MARK`]).
pub fn split_manual(index: &str) -> (&str, &str) {
    match index.split_once(MANUAL_MARK) {
        Some((auto, manual)) => (auto.trim_end(), manual.trim_start()),
        None => (index, ""),
    }
}

/// Text for the sections of the prompt that other crates fill. The agent asks
/// for them when a turn starts; an implementation must give the same text for
/// the same data so the prompt stays the same and can be cached.
pub trait PromptContext: Send + Sync {
    /// Section ③: one line `name: description` per skill this Bot knows and
    /// has on. Empty when it has none. Skills only a person calls come last,
    /// after [`MANUAL_MARK`].
    fn skills_index(&self, bot: i64) -> BoxFuture<'_, String>;

    /// Section ④, the part that is always there (pinned memory). Empty by default.
    fn memory_pinned(&self, _bot: i64) -> BoxFuture<'_, String> {
        Box::pin(async { String::new() })
    }

    /// Section ④, the part found for this message. Empty by default.
    fn memory_for_message(&self, _bot: i64, _text: &str) -> BoxFuture<'_, Carried> {
        Box::pin(async { Carried::default() })
    }
}

/// A [`PromptContext`] that adds nothing.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoContext;

impl PromptContext for NoContext {
    fn skills_index(&self, _bot: i64) -> BoxFuture<'_, String> {
        Box::pin(async { String::new() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_memory_parts_are_empty_unless_implemented() {
        let c = NoContext;
        assert!(c.skills_index(1).await.is_empty());
        assert!(c.memory_pinned(1).await.is_empty());
        assert!(c.memory_for_message(1, "hi").await.text().is_empty());
    }
}
