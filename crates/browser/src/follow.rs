//! Following the Bot's tab of a conversation as events: what the tab shows (`state`) and its pictures
//! (`frame`), for whoever shows them (FR-br-13). The host's page and a hand's feed both use it.

use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::page::Page;
use crate::pool::Browser;

/// One event of the tab: its name (`state` or `frame`) and its body.
pub type LiveEvent = (&'static str, Value);

/// How long a quiet page may go without a frame before the loop looks at the tab again.
const WAIT: Duration = Duration::from_millis(800);
/// How often the title and address are looked at again and the tab is checked to still be the Bot's (not per picture: a
/// busy page sends many pictures a second).
const CHECK_EVERY: Duration = Duration::from_millis(400);
/// How long to wait before looking for a tab again when there is none.
const IDLE: Duration = Duration::from_secs(1);

/// Tell the viewer `now` if it differs from `last`; `false` when the viewer is gone.
async fn tell(tx: &mpsc::Sender<LiveEvent>, last: &mut Value, now: Value) -> bool {
    if *last == now {
        return true;
    }
    if tx.send(("state", now.clone())).await.is_err() {
        return false;
    }
    *last = now;
    true
}

impl Browser {
    /// What the tab shows now, for the `state` event.
    async fn tab_state(&self, thread: i64, page: &Page) -> Value {
        let (url, title) = page.url_title().await;
        let tabs = self.thread_tabs(thread).await;
        let refused = self.refused(thread);
        json!({ "live": true, "url": url, "title": title, "taken": self.is_taken(thread), "tabs": tabs, "refused": refused })
    }

    /// Keep the viewer told what the tab shows, and end when the thread's tab is another one (`true`) or
    /// the viewer is gone (`false`); with the last state told. It is looked at beside the pictures, not
    /// between them: a busy page answers slowly, and no picture should wait for that.
    async fn watch_state(
        &self,
        thread: i64,
        page: &Page,
        tx: &mpsc::Sender<LiveEvent>,
        mut last: Value,
    ) -> (bool, Value) {
        loop {
            if !tell(tx, &mut last, self.tab_state(thread, page).await).await {
                return (false, last);
            }
            tokio::time::sleep(CHECK_EVERY).await;
            let current = self.live_page(thread).await;
            if current.as_ref().map(|p| &p.tab) != Some(&page.tab) {
                return (true, last);
            }
        }
    }

    /// Send the frames of `page` until the thread's tab is another one; `false` when the viewer is gone.
    async fn follow_page(
        &self,
        thread: i64,
        page: &Page,
        tx: &mpsc::Sender<LiveEvent>,
        last: &mut Value,
    ) -> bool {
        let Ok(mut cast) = self.watch(page).await else {
            tokio::time::sleep(IDLE).await;
            return true;
        };
        let state = self.watch_state(thread, page, tx, last.clone());
        tokio::pin!(state);
        loop {
            let frame = tokio::select! {
                () = tx.closed() => return false,
                (go_on, told) = &mut state => {
                    *last = told;
                    return go_on;
                }
                f = cast.next(WAIT) => f,
            };
            if let Some(f) = frame {
                let body = json!({ "data": f.data, "w": f.width, "h": f.height });
                if tx.send(("frame", body)).await.is_err() {
                    return false;
                }
            }
        }
    }

    /// Follow the tab of `thread` (whichever it is now, or none) until `tx` is closed.
    pub async fn follow(&self, thread: i64, tx: mpsc::Sender<LiveEvent>) {
        let mut last = Value::Null;
        loop {
            let Some(page) = self.live_page(thread).await else {
                // the profile may be open in the person's own window (#550): the page says so
                let none = json!({ "live": false, "own_window": self.person_window(thread) });
                if !tell(&tx, &mut last, none).await {
                    return;
                }
                tokio::select! {
                    () = tx.closed() => return,
                    () = tokio::time::sleep(IDLE) => continue,
                }
            };
            if !self.follow_page(thread, &page, &tx, &mut last).await {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests;
