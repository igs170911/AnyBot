//! What the agent asks of the memory's background work and of a model, without knowing either (FR-mem-26, NFR-mem-4).

use std::sync::Arc;

use crate::BoxFuture;

/// The memory's background tidying of a conversation. The agent tells it when a turn ended and
/// before it summarises; the work itself is done elsewhere and never makes a turn wait.
pub trait Curator: Send + Sync {
    /// A turn of `thread` (of `bot`) ended. Returns at once.
    fn turn_ended(&self, bot: i64, thread: i64);

    /// A turn of `thread` is about to start; the turn waits for this.
    fn turn_starts(&self, thread: i64) -> BoxFuture<'_, ()> {
        let _ = thread;
        Box::pin(async {})
    }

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

/// Several listeners to the end of a turn and to a summary: each one is told, in the order given.
#[derive(Clone, Default)]
pub struct Curators(Vec<Arc<dyn Curator>>);

impl Curators {
    /// The listeners, told in this order.
    pub fn new(listeners: Vec<Arc<dyn Curator>>) -> Self {
        Self(listeners)
    }
}

impl Curator for Curators {
    fn turn_ended(&self, bot: i64, thread: i64) {
        for one in &self.0 {
            one.turn_ended(bot, thread);
        }
    }

    fn turn_starts(&self, thread: i64) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            for one in &self.0 {
                one.turn_starts(thread).await;
            }
        })
    }

    fn before_summary(&self, thread: i64) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            for one in &self.0 {
                one.before_summary(thread).await;
            }
        })
    }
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

    #[derive(Default)]
    struct Count(std::sync::Mutex<Vec<(i64, i64)>>);

    impl Curator for Count {
        fn turn_ended(&self, bot: i64, thread: i64) {
            self.0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push((bot, thread));
        }
    }

    #[tokio::test]
    async fn every_listener_hears_the_end_of_a_turn() {
        let (a, b) = (Arc::new(Count::default()), Arc::new(Count::default()));
        let all = Curators::new(vec![a.clone(), b.clone()]);
        all.turn_ended(1, 2);
        all.before_summary(2).await;
        for one in [a, b] {
            let heard = one
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            assert_eq!(*heard, vec![(1, 2)]);
        }
    }
}
