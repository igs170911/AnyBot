//! The tab the Bot works in on a hand, as the host's live view sees it: followed when the host asks, and given the person's input.

use anybot_browser::Browser;
use anybot_machine::LiveBrowser;
use anybot_tools::BoxFuture;
use serde_json::Value;
use tokio::sync::mpsc;

/// The browser of a hand behind the host's live view of its tabs.
pub(crate) struct HandTabs(pub Browser);

impl LiveBrowser for HandTabs {
    fn follow(&self, thread: i64, out: mpsc::Sender<(&'static str, Value)>) -> BoxFuture<'_, ()> {
        Box::pin(async move { self.0.follow(thread, out).await })
    }

    fn input(&self, thread: i64, input: Value) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async move {
            self.0
                .input(thread, &input)
                .await
                .map_err(|e| e.to_string())
        })
    }

    fn keep_bots(&self, alive: Vec<i64>) -> BoxFuture<'_, ()> {
        Box::pin(async move { self.0.keep_bots(&alive).await })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use anybot_tools::test_support::{AllowAll, setup};
    use serde_json::json;

    use super::*;

    #[tokio::test]
    async fn a_hand_without_a_tab_follows_it_as_not_live_and_refuses_input() {
        let s = setup("hand-tab", 0).await;
        let tabs = HandTabs(Browser::new(s.db.clone(), Arc::new(AllowAll)));
        let (tx, mut rx) = mpsc::channel(4);
        let thread = s.thread;
        let task = tokio::spawn(async move { tabs.follow(thread, tx).await });
        let (name, body) = rx.recv().await.expect("a state event");
        assert_eq!((name, &body["live"]), ("state", &json!(false)));
        drop(rx);
        let _ = task.await;
        let tabs = HandTabs(Browser::new(s.db.clone(), Arc::new(AllowAll)));
        assert!(
            tabs.input(thread, json!({"type": "key", "key": "a"}))
                .await
                .is_err()
        );
    }
}
