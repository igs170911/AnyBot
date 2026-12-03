//! The seam of the check before publishing (FR-br-19): the browser asks, whoever has a model answers.

use crate::BoxFuture;

/// Reads the words about to be sent and says whether they may go out.
pub trait PostCheck: Send + Sync {
    /// `Ok(None)`: send it (the check is off for this Bot, or the words pass).
    /// `Ok(Some(why))`: do not send; `why` says what is wrong. `Err`: the check could
    /// not run (no answer, not understood), so the person is asked what to do.
    fn check(&self, bot: i64, text: &str) -> BoxFuture<'_, Result<Option<String>, String>>;
}

/// A [`PostCheck`] that lets everything through.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoPostCheck;

impl PostCheck for NoPostCheck {
    fn check(&self, _bot: i64, _text: &str) -> BoxFuture<'_, Result<Option<String>, String>> {
        Box::pin(async { Ok(None) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn no_check_lets_everything_through() {
        assert_eq!(NoPostCheck.check(1, "hello").await, Ok(None));
    }
}
