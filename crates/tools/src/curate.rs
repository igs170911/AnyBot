//! What the agent asks of the memory's background work and of a model, without knowing either (FR-mem-26, NFR-mem-4).

use crate::BoxFuture;

/// The memory's background tidying of a conversation. The agent tells it when a turn ended and
/// before it summarises; the work itself is done elsewhere and never makes a turn wait.
pub trait Curator: Send + Sync {
    /// A turn of `thread` (of `bot`) ended. Returns at once.
    fn turn_ended(&self, bot: i64, thread: i64);

    /// Take in what `thread` said so far before it is summarised (FR-mem-26).
    fn before_summary(&self, thread: i64) -> BoxFuture<'_, ()> {
        let _ = thread;
        Box::pin(async {})
    }
}

/// A [`Curator`] that does nothing.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoCurator;

impl Curator for NoCurator {
    fn turn_ended(&self, _bot: i64, _thread: i64) {}
}

/// One question to the models a Bot has: a system text and a user text in, the answer text out.
/// The Bot's own models are tried in order (its main model, then the fallbacks); there is no
/// separate "summary model" setting. Shared by everything that needs a one-off model call
/// (memory tidying, the journal, the browser's check before publishing).
pub trait ModelAsk: Send + Sync {
    /// The answer, or why none of the Bot's models gave one (no model, or all failed).
    fn ask(&self, bot: i64, system: &str, user: &str) -> BoxFuture<'_, Result<String, String>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn no_curator_does_nothing() {
        let c = NoCurator;
        c.turn_ended(1, 2);
        c.before_summary(2).await;
    }
}
