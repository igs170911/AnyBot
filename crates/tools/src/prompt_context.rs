//! What the server adds to a Bot's prompt that the agent does not own: the
//! skill list (③) and the memory (④) of FR-loop-1.

use crate::BoxFuture;

/// Text for the sections of the prompt that other crates fill. The agent asks
/// for them when a turn starts; an implementation must give the same text for
/// the same data so the prompt stays the same and can be cached.
pub trait PromptContext: Send + Sync {
    /// Section ③: one line `name: description` per skill this Bot knows and
    /// has on. Empty when it has none.
    fn skills_index(&self, bot: i64) -> BoxFuture<'_, String>;

    /// Section ④, the part that is always there (pinned memory). Empty by default.
    fn memory_pinned(&self, _bot: i64) -> BoxFuture<'_, String> {
        Box::pin(async { String::new() })
    }

    /// Section ④, the part found for this message. Empty by default.
    fn memory_for_message(&self, _bot: i64, _text: &str) -> BoxFuture<'_, String> {
        Box::pin(async { String::new() })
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
        assert!(c.memory_for_message(1, "hi").await.is_empty());
    }
}
