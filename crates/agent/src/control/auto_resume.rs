//! After a restart, the work that was running goes on by itself (#561): the old AnyBot kept a Bot
//! working until it was done; a restart or a crash must not leave it waiting for 「繼續」.
//! A conversation that was cut off three times in a row is left for the person (a crash loop).
//!
//! Whatever a conversation waits for (a turn that was cut off, a message no turn had read yet, a background command
//! that ended with AnyBot), it is looked at once, under its lock, and at most one turn begins for all of it.

use anybot_store::{Event, Thread};
use serde_json::{Value, json};

use crate::agent::Agent;
use crate::error::{Error, Result};
use crate::interject::thread_event;
use crate::projection::queue_of;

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
        let cut = self.db().open_turn_threads(since_ms).await?;
        let mut ids = cut.clone();
        let waiting = self.db().unread_threads(since_ms).await?;
        for id in waiting
            .into_iter()
            .chain(self.threads_with_lost_jobs().await?)
        {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        let mut went_on = Vec::new();
        for id in ids {
            // one conversation that cannot go on does not keep the others waiting
            match self.go_on_after_restart(id, cut.contains(&id)).await {
                Ok(true) => went_on.push(id),
                Ok(false) => {}
                Err(e) => eprintln!("thread {id} could not go on after the restart: {e}"),
            }
        }
        Ok(went_on)
    }

    /// Go on with one conversation (`cut_off`: its last turn was cut off lately). Whether a turn began.
    async fn go_on_after_restart(&self, id: i64, cut_off: bool) -> Result<bool> {
        let l = self.lock_of(id);
        let _g = l.lock().await;
        let thread = match self.thread(id).await {
            Err(Error::NotFound) => return Ok(false),
            other => other?,
        };
        // the person wrote before this ran: that turn closed the one cut off and read what waited, and hears of the
        // commands like of any that end while it runs
        if self.active(id).is_some() {
            self.end_lost_jobs(&thread).await?;
            return Ok(false);
        }
        self.ensure_writable()?;
        let ends = self
            .db()
            .thread_events_of_kind(id, "turn.ended", 0, u64::MAX)
            .await?;
        let unread = self.unread(id).await?;
        let queue = queue_of(&self.db().thread_interjections(id).await?);
        let (turned, open) = self.db().last_turn(id).await?;
        // the turn that was cut off is closed now; it counts as one more cut
        let loops = cuts_in_a_row(&ends) + usize::from(cut_off) >= CUTS_IN_A_ROW;
        let wrote_since = unread || (!open && queue.iter().any(|q| q.seq > turned));
        self.recover(&thread).await?;
        self.end_lost_jobs(&thread).await?;
        let may_begin = wrote_since || !loops;
        let woken = self.tell_ended_jobs(&thread, may_begin).await?;
        if !may_begin {
            return Ok(false);
        }
        // the messages in the queue are read after the turn that goes on, or make one
        let begins = cut_off || unread || self.drain_queue(&thread, &[]).await? > 0 || woken;
        if begins {
            self.start(&thread);
        }
        Ok(begins)
    }

    /// Whether the newest message of the conversation was read by no turn, and the person did not take it back by
    /// stopping while it waited. The caller holds the thread's lock and no runner is active.
    async fn unread(&self, thread_id: i64) -> Result<bool> {
        let Some(said) = self.db().last_user_seq(thread_id).await? else {
            return Ok(false);
        };
        // what was written during a turn was read by it
        let (turned, open) = self.db().last_turn(thread_id).await?;
        if open || said < turned {
            return Ok(false);
        }
        let taken_back = self
            .db()
            .thread_interjections(thread_id)
            .await?
            .iter()
            .filter(|e| e.data.kind == "interject.cancelled")
            .filter_map(|e| serde_json::from_str::<Value>(&e.data.body).ok())
            .any(|b| b["queue_seq"].as_u64() == Some(said));
        Ok(!taken_back)
    }

    /// Begin the turn of a message that none was begun for. Whether one runs now.
    pub(crate) async fn begin_unread(&self, thread_id: i64) -> Result<bool> {
        let l = self.lock_of(thread_id);
        let _g = l.lock().await;
        if self.active(thread_id).is_some() {
            return Ok(true);
        }
        if !self.unread(thread_id).await? {
            return Ok(false);
        }
        let thread = self.thread(thread_id).await?;
        self.ensure_writable()?;
        self.start(&thread);
        Ok(true)
    }

    /// The person stopped the conversation while its message waited for a free place: a restart must not answer it.
    /// The caller holds the thread's lock.
    pub(crate) async fn take_back_unread(&self, thread: &Thread) -> Result<()> {
        if self.active(thread.id).is_some() || !self.unread(thread.id).await? {
            return Ok(());
        }
        if let Some(said) = self.db().last_user_seq(thread.id).await? {
            let body = json!({ "queue_seq": said });
            self.db()
                .append(thread_event(thread, "interject.cancelled", &body))
                .await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod left_tests;
#[cfg(test)]
mod tests;
