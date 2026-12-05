//! Closing tabs and browsers when a turn ends (FR-br-4), and a deleted Bot's profile (#532).

use std::sync::atomic::Ordering;

use anybot_store::ViewCtx;

use super::{Browser, Owner};

impl Browser {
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
        // the turn is over: whatever the person was driving goes back
        self.set_taken(owner.thread_id, false);
        self.forget_person_tabs(owner);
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
            if close_all && run.tabs.is_empty() {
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
}
