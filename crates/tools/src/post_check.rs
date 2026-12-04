//! The seam of the check before publishing (FR-br-19): the browser asks, whoever has a model answers.

use crate::{BoxFuture, ToolContext};

/// Reads the words about to be sent and says whether they may go out.
pub trait PostCheck: Send + Sync {
    /// `Ok(None)`: send it (the check is off for this Bot, or the words pass).
    /// `Ok(Some(why))`: do not send; `why` says what is wrong. `Err`: the check could
    /// not run (no answer, not understood), so the person is asked what to do.
    /// `ctx` is the call that is about to send (its Bot, and where it runs).
    fn check<'a>(
        &'a self,
        ctx: &'a ToolContext,
        text: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, String>>;
}

/// A [`PostCheck`] that lets everything through.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoPostCheck;

impl PostCheck for NoPostCheck {
    fn check<'a>(
        &'a self,
        _ctx: &'a ToolContext,
        _text: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, String>> {
        Box::pin(async { Ok(None) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn no_check_lets_everything_through() {
        let s = crate::test_support::setup("tools-no-post-check", 0).await;
        let (ctx, _stop) = s.ctx("c1");
        assert_eq!(NoPostCheck.check(&ctx, "hello").await, Ok(None));
    }
}
