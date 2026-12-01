//! Sending messages: straight in, queued behind the running turn, or at once.

#[cfg(test)]
mod tests;

use anybot_store::{NewEvent, Thread};
use serde_json::{Value, json};

use crate::agent::{Active, Agent};
use crate::error::Result;
use crate::projection::queue_of;
use crate::runner;

/// What to do with a message sent while a turn runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendMode {
    /// Wait for the turn to end, then run next.
    Queue,
    /// Stop the turn and run this now.
    Now,
}

/// What `send` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SendOutcome {
    /// Seq of the stored event.
    pub seq: u64,
    /// Whether the message was queued instead of started.
    pub queued: bool,
    /// Whether the same `client_id` had been stored before (nothing was done).
    pub duplicate: bool,
}

fn thread_event(thread: &Thread, kind: &str, body: Value) -> NewEvent {
    let mut e = NewEvent::new(kind, "user", body.to_string());
    e.bot_id = Some(thread.bot_id);
    e.thread_id = Some(thread.id);
    e
}

impl Agent {
    /// Send a message into the thread. A repeated `client_id` does nothing.
    pub async fn send(
        &self,
        thread_id: i64,
        client_id: String,
        text: String,
        mode: SendMode,
    ) -> Result<SendOutcome> {
        let thread = self.thread(thread_id).await?;
        let l = self.lock_of(thread_id);
        let _g = l.lock().await;
        if let Some(active) = self.active(thread_id) {
            let mut e = thread_event(&thread, "interject.queued", json!({ "text": text }));
            e.client_id = Some(client_id);
            let (seq, new) = self.db().append_if_new(e).await?;
            if new && mode == SendMode::Now {
                Self::push_first(&active, seq);
                active.stop.send_replace(true);
            }
            return Ok(SendOutcome {
                seq,
                queued: true,
                duplicate: !new,
            });
        }
        self.recover(&thread).await?;
        let older = self.drain_queue(&thread, &[]).await?;
        let mut e = thread_event(&thread, "chat.user", json!({ "text": text }));
        e.client_id = Some(client_id);
        let (seq, new) = self.db().append_if_new(e).await?;
        if new || older > 0 {
            self.start(&thread);
        }
        Ok(SendOutcome {
            seq,
            queued: false,
            duplicate: !new,
        })
    }

    /// Take a message back out of the queue. `false` if it is not queued.
    pub async fn cancel_queued(&self, thread_id: i64, seq: u64) -> Result<bool> {
        let thread = self.thread(thread_id).await?;
        let l = self.lock_of(thread_id);
        let _g = l.lock().await;
        if !self.is_queued(&thread, seq).await? {
            return Ok(false);
        }
        let e = thread_event(&thread, "interject.cancelled", json!({ "queue_seq": seq }));
        self.db().append(e).await?;
        Ok(true)
    }

    /// Run a queued message now: stop the running turn, if any, and send
    /// this message first. `false` if it is not queued.
    pub async fn promote_queued(&self, thread_id: i64, seq: u64) -> Result<bool> {
        let thread = self.thread(thread_id).await?;
        let l = self.lock_of(thread_id);
        let _g = l.lock().await;
        if !self.is_queued(&thread, seq).await? {
            return Ok(false);
        }
        if let Some(active) = self.active(thread_id) {
            Self::push_first(&active, seq);
            active.stop.send_replace(true);
        } else {
            self.drain_queue(&thread, &[seq]).await?;
            self.start(&thread);
        }
        Ok(true)
    }

    async fn is_queued(&self, thread: &Thread, seq: u64) -> Result<bool> {
        let events = self.db().thread_interjections(thread.id).await?;
        Ok(queue_of(&events).iter().any(|q| q.seq == seq))
    }

    /// Turn every queued message into a `chat.user` event, the ones in
    /// `first` ahead of the rest. Returns how many. The caller holds the
    /// thread's lock.
    pub(crate) async fn drain_queue(&self, thread: &Thread, first: &[u64]) -> Result<usize> {
        let events = self.db().thread_interjections(thread.id).await?;
        let mut queue = queue_of(&events);
        queue.sort_by_key(|q| {
            first
                .iter()
                .position(|s| *s == q.seq)
                .map_or((1, q.seq), |p| (0, p as u64))
        });
        for q in &queue {
            let promoted =
                thread_event(thread, "interject.promoted", json!({ "queue_seq": q.seq }));
            self.db().append(promoted).await?;
            let user = thread_event(
                thread,
                "chat.user",
                json!({ "text": q.text, "from_queue": q.seq }),
            );
            self.db().append(user).await?;
        }
        Ok(queue.len())
    }

    /// Start the thread's runner; the caller holds its lock.
    pub(crate) fn start(&self, thread: &Thread) {
        let active: std::sync::Arc<Active> = self.activate(thread.id);
        tokio::spawn(runner::run_thread(self.clone(), thread.clone(), active));
    }
}
