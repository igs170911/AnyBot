//! Closing tabs and browsers when a turn ends (FR-br-4), and a deleted Bot's profile (#532).

use std::sync::atomic::Ordering;

use anybot_store::ViewCtx;

use anybot_tools::ToolContext;

use super::Browser;
use crate::error::Error;
use crate::launch::{Display, StartBlocked};

/// Whose tab it is: tabs belong to one turn of one thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Owner {
    /// The Bot.
    pub bot_id: i64,
    /// The thread.
    pub thread_id: i64,
    /// The turn.
    pub turn_id: i64,
}

impl Owner {
    /// The owner of the tabs `ctx`'s call opens.
    pub fn of(ctx: &ToolContext) -> Self {
        Self {
            bot_id: ctx.bot_id,
            thread_id: ctx.thread_id,
            turn_id: ctx.turn_id,
        }
    }
}

impl Browser {
    /// Where the browser's windows are: as the last one started, else as the next one will be (its own windows).
    pub fn display(&self) -> Display {
        self.inner
            .display
            .lock()
            .ok()
            .and_then(|d| *d)
            .unwrap_or(Display::Own)
    }

    /// Why the browser last refused to start, if anything blocked it.
    pub fn blocked(&self) -> Option<StartBlocked> {
        self.inner.blocked.lock().ok().and_then(|b| *b)
    }

    /// Record a startup block reason (tests and server diagnostics).
    pub fn set_blocked(&self, why: Option<StartBlocked>) {
        if let Ok(mut b) = self.inner.blocked.lock() {
            *b = why;
        }
    }

    pub(super) fn note_started(&self, display: Display) {
        if let Ok(mut d) = self.inner.display.lock() {
            *d = Some(display);
        }
        self.set_blocked(None);
    }

    pub(super) fn note_start_error(&self, err: &Error) {
        if matches!(err, Error::UsernsBlocked) {
            self.set_blocked(Some(StartBlocked::Userns));
        }
    }

    /// Watch the event table for the end of turns, once; each end closes that
    /// turn's tabs and, if nobody else uses the browser and the setting says
    /// so, the browser itself.
    pub(super) fn watch_turns(&self) {
        if self.inner.watching.swap(true, Ordering::Relaxed) {
            return;
        }
        let this = self.clone();
        let mut rx = this.inner.db.subscribe();
        tokio::spawn(async move {
            let mut seen = this.inner.db.tail_seq().await.unwrap_or(0);
            loop {
                // a lagging receiver only means several events arrived at once
                if rx.recv().await == Err(tokio::sync::broadcast::error::RecvError::Closed) {
                    break;
                }
                let Ok(events) = this.inner.db.read_since(seen, 500).await else {
                    continue;
                };
                for e in events {
                    seen = seen.max(e.seq);
                    if e.data.kind != "turn.ended" {
                        continue;
                    }
                    if let (Some(bot_id), Some(thread_id), Some(turn_id)) =
                        (e.data.bot_id, e.data.thread_id, e.data.turn_id)
                    {
                        let owner = Owner {
                            bot_id,
                            thread_id,
                            turn_id,
                        };
                        this.end_turn(owner).await;
                    }
                }
            }
        });
    }

    /// The turn of `owner` is over: close its tabs, and the browser when it is idle.
    pub async fn end_turn(&self, owner: Owner) {
        self.note_left(owner.thread_id).await;
        if self.is_held(owner.thread_id) {
            self.keep_for_person(owner).await;
            return;
        }
        // the turn is over: whatever the person was driving goes back
        self.set_taken(owner.thread_id, false);
        self.close_tabs(owner).await;
    }

    /// Close the tabs of `owner`, and the browser when it is idle.
    pub(super) async fn close_tabs(&self, owner: Owner) {
        let ctx = ViewCtx {
            bot: None,
            device: None,
        };
        let close_all = self
            .inner
            .db
            .get_setting("browser.close_when_done", ctx)
            .await
            .map_or(true, |(v, _)| v.as_bool().unwrap_or(true));
        let mut all = self.inner.running.lock().await;
        let mut idle = Vec::new();
        for (id, run) in all.iter_mut() {
            let (gone, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut run.tabs)
                .into_iter()
                .partition(|e| e.owner == owner);
            run.tabs = kept;
            for e in gone {
                run.inst.close_tab(&e.page.tab.target_id).await;
            }
            // the person's own browser is theirs to quit, and asks them again for a new connection
            if close_all && run.tabs.is_empty() && !run.inst.cdp().is_persons() {
                idle.push(*id);
            }
        }
        for id in idle {
            if let Some(run) = all.remove(&id) {
                run.inst.shutdown().await;
            }
        }
    }

    /// Forget profile `id` (its Bot was deleted, #532): quit its browser and delete its folder,
    /// logins and all.
    pub async fn remove_profile(&self, id: i64) {
        let run = self.inner.running.lock().await.remove(&id);
        if let Some(run) = run {
            run.inst.shutdown().await;
        }
        let _ = tokio::fs::remove_dir_all(self.profile_dir(id)).await;
    }

    /// Forget the profiles of every Bot not in `alive` (on a hand, when the host says which Bots
    /// there are): the ones only such a Bot used go, folders and logins and all.
    pub async fn keep_bots(&self, alive: &[i64]) {
        let Ok(bots) = self.inner.db.browser_profile_bots().await else {
            return;
        };
        for bot in bots.into_iter().filter(|b| !alive.contains(b)) {
            for id in self
                .inner
                .db
                .delete_own_browser_profiles(bot)
                .await
                .unwrap_or_default()
            {
                self.remove_profile(id).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use anybot_tools::test_support::{AllowAll, setup};

    use super::Browser;

    // #554: a hand told which Bots there are deletes every other Bot's profiles, folders included
    #[tokio::test]
    async fn the_profiles_of_bots_that_are_gone_are_deleted_with_their_folders() {
        let s = setup("keep-bots", 0).await;
        let b = Browser::new(s.db.clone(), Arc::new(AllowAll));
        let kept = s.db.default_browser_profile(1, "A").await.unwrap();
        let gone = s.db.default_browser_profile(9, "Gone").await.unwrap();
        for id in [kept.id, gone.id] {
            std::fs::create_dir_all(b.profile_dir(id).join("Default")).unwrap();
        }
        b.keep_bots(&[1]).await;
        assert!(b.profile_dir(kept.id).is_dir());
        assert!(!b.profile_dir(gone.id).exists());
        assert_eq!(s.db.browser_profile_bots().await.unwrap(), vec![1]);
    }

    #[tokio::test]
    async fn sandbox_block_is_recorded_until_a_browser_starts() {
        let s = setup("start-blocked", 0).await;
        let b = Browser::new(s.db, Arc::new(AllowAll));
        assert_eq!(b.blocked(), None);
        b.note_start_error(&crate::error::Error::Closed);
        assert_eq!(b.blocked(), None);
        b.note_start_error(&crate::error::Error::UsernsBlocked);
        assert_eq!(b.blocked(), Some(crate::launch::StartBlocked::Userns));
        assert_eq!(b.blocked().map(|w| w.code()), Some("userns_blocked"));
        b.note_started(crate::launch::Display::Own);
        assert_eq!(b.blocked(), None);
    }
}
