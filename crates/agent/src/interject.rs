//! Sending messages: straight in, queued behind the running turn, or at once.

#[cfg(test)]
mod invariants_tests;
#[cfg(test)]
mod tests;

use anybot_store::{NewEvent, Thread};
use serde_json::{Value, json};

use crate::agent::{Agent, Decision, lock};
use crate::error::Result;
use crate::projection::queue_of;

/// What to do with a message sent while a turn runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendMode {
    /// Wait for the turn to end, then run next.
    Queue,
    /// Stop the turn and run this now.
    Now,
}

/// Extra context attached to a sent user message.
#[derive(Debug, Default, Clone)]
pub struct SendOpts {
    /// Files (`{id, name, bytes, image, mime}` each, already stored) sent with the message.
    pub files: Vec<Value>,
    /// Workflow open on the canvas beside the chat (FR-wf-22).
    pub canvas: Option<Value>,
    /// Sent from live voice chat (keeps memory, omits tools and heavy visual markup).
    pub voice: bool,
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

/// Whether the turn has begun running tools, so it reads 「立刻插話」 itself.
fn in_loop(active: &crate::agent::Active) -> bool {
    active.in_loop.load(std::sync::atomic::Ordering::Relaxed)
}

pub(crate) fn thread_event(thread: &Thread, kind: &str, body: &Value) -> NewEvent {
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
        self.send_with(thread_id, client_id, text, mode, Vec::new())
            .await
    }

    /// [`Agent::send`] with files (`{id, name, bytes, image, mime}` each,
    /// already stored) that go along with the message.
    pub async fn send_with(
        &self,
        thread_id: i64,
        client_id: String,
        text: String,
        mode: SendMode,
        files: Vec<Value>,
    ) -> Result<SendOutcome> {
        self.send_beside(thread_id, client_id, text, mode, files, None)
            .await
    }

    /// [`Agent::send_with`] typed beside an open workflow canvas (FR-wf-22):
    /// `canvas` (`{id, name}`) goes along, and the model reads which one it is.
    pub async fn send_beside(
        &self,
        thread_id: i64,
        client_id: String,
        text: String,
        mode: SendMode,
        files: Vec<Value>,
        canvas: Option<Value>,
    ) -> Result<SendOutcome> {
        self.send_chat(
            thread_id,
            client_id,
            text,
            mode,
            SendOpts {
                files,
                canvas,
                voice: false,
            },
        )
        .await
    }

    /// Send a user message with optional attachments, canvas reference, and voice flag.
    pub async fn send_chat(
        &self,
        thread_id: i64,
        client_id: String,
        text: String,
        mode: SendMode,
        opts: SendOpts,
    ) -> Result<SendOutcome> {
        let SendOpts {
            files,
            canvas,
            voice,
        } = opts;
        self.ensure_writable()?;
        let thread = self.thread(thread_id).await?;
        // any message, an interjection too, lifts this thread's refusals (FR-gate-16)
        self.toolbox().gate().user_spoke(thread_id);
        let l = self.lock_of(thread_id);
        let _g = l.lock().await;
        if let Some(active) = self.active(thread_id) {
            let mut body = json!({ "text": text, "now": mode == SendMode::Now });
            if !files.is_empty() {
                body["attachments"] = json!(files);
            }
            if let Some(c) = &canvas {
                body["canvas"] = c.clone();
            }
            if voice {
                body["voice"] = json!(true);
            }
            let mut e = thread_event(&thread, "interject.queued", &body);
            e.client_id = Some(client_id);
            let (seq, new) = self.db().append_if_new(e).await?;
            // a turn waiting at a card reads nothing else: what the person writes is the answer to it
            if new
                && files.is_empty()
                && canvas.is_none()
                && self.answer_card(&thread, &active, seq, &text).await?
            {
                return Ok(SendOutcome {
                    seq,
                    queued: false,
                    duplicate: false,
                });
            }
            // A turn that is running tools reads this at its next step; one
            // that is only writing is stopped and this runs next.
            if new && mode == SendMode::Now && !in_loop(&active) {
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
        let mut body = json!({ "text": text });
        if !files.is_empty() {
            body["attachments"] = json!(files);
        }
        if let Some(c) = canvas {
            body["canvas"] = c;
        }
        if voice {
            body["voice"] = json!(true);
        }
        let mut e = thread_event(&thread, "chat.user", &body);
        e.client_id = Some(client_id);
        let (seq, new) = self.db().append_if_new(e).await?;
        if new {
            self.db().touch_thread(thread_id).await?;
        }
        if new || older > 0 {
            self.start(&thread);
        }
        Ok(SendOutcome {
            seq,
            queued: false,
            duplicate: !new,
        })
    }

    /// The turn waits at a card (the Bot's question, the step limit, being stuck): the message `seq` the person just
    /// wrote becomes the answer, shown as their message. Without this it waited in the queue for the end of a turn
    /// that was itself waiting for them. `false` when no card waits.
    async fn answer_card(
        &self,
        thread: &Thread,
        active: &crate::agent::Active,
        seq: u64,
        text: &str,
    ) -> Result<bool> {
        let answered = self
            .toolbox()
            .questions()
            .answer(thread.id, text.to_owned())
            || lock(&active.decision)
                .take()
                .is_some_and(|tx| tx.send(Decision::Teach(text.to_owned())).is_ok());
        if answered {
            let db = self.db();
            db.append(thread_event(
                thread,
                "interject.promoted",
                &json!({ "queue_seq": seq }),
            ))
            .await?;
            let body = json!({ "text": text, "from_queue": seq, "interjected": true });
            db.append(thread_event(thread, "chat.user", &body)).await?;
        }
        Ok(answered)
    }

    /// Stop the running turn. The messages still waiting in the queue were
    /// not read by it: they are taken out of the queue and handed back (oldest
    /// first) instead of becoming a new turn. Returns whether anything was
    /// running, and the texts.
    pub async fn stop_and_return(&self, thread_id: i64) -> Result<(bool, Vec<String>)> {
        let thread = self.thread(thread_id).await?;
        let l = self.lock_of(thread_id);
        let _g = l.lock().await;
        let mut returned = Vec::new();
        if self.active(thread_id).is_some() {
            let events = self.db().thread_interjections(thread_id).await?;
            for q in queue_of(&events) {
                let body = json!({ "queue_seq": q.seq, "returned": true });
                self.db()
                    .append(thread_event(&thread, "interject.cancelled", &body))
                    .await?;
                returned.push(q.text);
            }
        }
        Ok((self.stop(thread_id), returned))
    }

    /// Take a message back out of the queue. `false` if it is not queued.
    pub async fn cancel_queued(&self, thread_id: i64, seq: u64) -> Result<bool> {
        let thread = self.thread(thread_id).await?;
        let l = self.lock_of(thread_id);
        let _g = l.lock().await;
        if !self.is_queued(&thread, seq).await? {
            return Ok(false);
        }
        let e = thread_event(&thread, "interject.cancelled", &json!({ "queue_seq": seq }));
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
            if !in_loop(&active) {
                Self::push_first(&active, seq);
                active.stop.send_replace(true);
            }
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
                thread_event(thread, "interject.promoted", &json!({ "queue_seq": q.seq }));
            self.db().append(promoted).await?;
            let mut body = json!({ "text": q.text, "from_queue": q.seq });
            if !q.attachments.is_empty() {
                body["attachments"] = json!(q.attachments);
            }
            if let Some(c) = &q.canvas {
                body["canvas"] = c.clone();
            }
            if q.voice {
                body["voice"] = json!(true);
            }
            let user = thread_event(thread, "chat.user", &body);
            self.db().append(user).await?;
        }
        Ok(queue.len())
    }
}
