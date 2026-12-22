//! After a restart, the work that was running goes on by itself (#561): the old AnyBot kept a Bot
//! working until it was done; a restart or a crash must not leave it waiting for 「繼續」.
//! A conversation that was cut off three times in a row is left for the person (a crash loop).

use anybot_store::Event;
use serde_json::Value;

use crate::agent::Agent;
use crate::error::Result;

/// How old a cut-off turn may be and still go on by itself.
pub const RESUME_WITHIN_MS: i64 = 24 * 3600 * 1000;
/// Cut-offs in a row after which it stops going on by itself.
const CUTS_IN_A_ROW: usize = 3;

/// How many of the newest turn ends were cut-offs, in a row.
fn cuts_in_a_row(ends: &[Event]) -> usize {
    ends.iter()
        .rev()
        .take_while(|e| {
            serde_json::from_str::<Value>(&e.data.body)
                .ok()
                .and_then(|b| {
                    b.get("error_kind")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                })
                .is_some_and(|k| k == "interrupted")
        })
        .count()
}

impl Agent {
    /// Keep the turns a stop cut off open until [`Agent::resume_interrupted`] has run: the page that opens a
    /// conversation at once after a restart must not close the turn the resume goes on with.
    pub fn hold_cut_off_work(&self) {
        self.inner
            .holding
            .store(true, std::sync::atomic::Ordering::Release);
    }

    /// Go on with every turn that a stop cut off since `since_ms`; the conversations that went on.
    pub async fn resume_interrupted(&self, since_ms: i64) -> Result<Vec<i64>> {
        let went = self.resume_each(since_ms).await;
        self.inner
            .holding
            .store(false, std::sync::atomic::Ordering::Release);
        went
    }

    async fn resume_each(&self, since_ms: i64) -> Result<Vec<i64>> {
        let mut went_on = Vec::new();
        for id in self.db().open_turn_threads(since_ms).await? {
            // the turn that was cut off is closed first; it counts as one more cut
            let ends_before = self
                .db()
                .thread_events_of_kind(id, "turn.ended", 0, u64::MAX)
                .await?;
            if cuts_in_a_row(&ends_before) + 1 >= CUTS_IN_A_ROW {
                if let Ok(thread) = self.thread(id).await {
                    let l = self.lock_of(id);
                    let _g = l.lock().await;
                    self.recover(&thread).await?;
                }
                continue;
            }
            if self.resume(id).await.is_ok() {
                went_on.push(id);
            }
        }
        Ok(went_on)
    }
}

#[cfg(test)]
mod tests;
