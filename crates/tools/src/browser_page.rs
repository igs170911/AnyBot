//! The seam between a step handed to the person and the Bot's own browser (#670): the handover
//! watches the page the person works on, the browser crate answers.

use crate::BoxFuture;

/// The page the Bot's own browser shows in a conversation.
pub trait BrowserPage: Send + Sync {
    /// The address, title and words of the conversation's tab now; `None` when it has no tab here.
    fn text(&self, thread_id: i64) -> BoxFuture<'_, Option<String>>;
}

/// A [`BrowserPage`] with no browser: there is never a page.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoBrowserPage;

impl BrowserPage for NoBrowserPage {
    fn text(&self, _thread_id: i64) -> BoxFuture<'_, Option<String>> {
        Box::pin(async { None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn no_browser_has_no_page() {
        assert_eq!(NoBrowserPage.text(1).await, None);
    }
}
