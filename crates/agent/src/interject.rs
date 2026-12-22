//! Sending messages: straight in, queued behind the running turn, or at once.

mod command;
#[cfg(test)]
mod command_tests;
#[cfg(test)]
mod invariants_tests;
#[cfg(test)]
mod tests;

use anybot_store::{NewEvent, Thread};
use serde_json::{Value, json};

use crate::agent::{Active, Agent, Decision, lock};
use crate::error::Result;
use crate::goal::mode::Mode;
use crate::projection::{QueuedItem, queue_of};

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

impl SendOpts {
    /// The message's event body with what goes along with it.
    fn beside(&self, mut body: Value) -> Value {
        if !self.files.is_empty() {
            body["attachments"] = json!(self.files);
        }
        if let Some(c) = &self.canvas {
            body["canvas"] = c.clone();
        }
        if self.voice {
            body["voice"] = json!(true);
        }
        body
    }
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
fn in_loop(active: &Active) -> bool {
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
        self.ensure_writable()?;
        let thread = self.thread(thread_id).await?;
        // any message, an interjection too, lifts this thread's refusals (FR-gate-16)
        self.toolbox().gate().user_spoke(thread_id);
        let l = self.lock_of(thread_id);
        let _g = l.lock().await;
        if let Some(active) = self.active(thread_id) {
            let body = opts.beside(json!({ "text": text, "now": mode == SendMode::Now }));
            let mut e = thread_event(&thread, "interject.queued", &body);
            e.client_id = Some(client_id);
            let (seq, new) = self.db().append_if_new(e).await?;
            let queued = !new
                || self
                    .wait_or_run(&thread, &active, seq, &text, mode, &opts)
                    .await?;
            return Ok(SendOutcome {
                seq,
                queued,
                duplicate: !new,
            });
        }
        self.recover(&thread).await?;
        let mut older = 0;
        loop {
            match self.drain_queue(&thread, &[]).await? {
                0 => break,
                n => older += n,
            }
        }
        let mut e = thread_event(&thread, "chat.user", &opts.beside(json!({ "text": text })));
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

    /// What the running turn does with the message `seq` that was just queued behind it. `false` when it took the
    /// message as the answer to its card, so it waits no more.
    async fn wait_or_run(
        &self,
        thread: &Thread,
        active: &Active,
        seq: u64,
        text: &str,
        mode: SendMode,
        opts: &SendOpts,
    ) -> Result<bool> {
        let command = self.command(thread, text, opts.voice).await?;
        if command != Mode::Plain {
            // a command begins its own turn: at once when it was sent so, when it gives up what runs, or when what
            // runs waits for the person anyway
            if mode == SendMode::Now
                || command::gives_up(command)
                || self.waits_at_card(thread.id, active)
            {
                Self::run_first(active, seq);
            }
            return Ok(true);
        }
        // a turn waiting at a card reads nothing else: what the person writes is the answer to it
        if opts.files.is_empty()
            && opts.canvas.is_none()
            && self.answer_card(thread, active, seq, text).await?
        {
            return Ok(false);
        }
        // A turn that is running tools reads this at its next step; one
        // that is only writing is stopped and this runs next.
        if mode == SendMode::Now && !in_loop(active) {
            Self::run_first(active, seq);
        }
        Ok(true)
    }

    /// The turn waits at a card (the Bot's question, the step limit, being stuck): the message `seq` the person just
    /// wrote becomes the answer, shown as their message. Without this it waited in the queue for the end of a turn
    /// that was itself waiting for them. `false` when no card waits.
    async fn answer_card(
        &self,
        thread: &Thread,
        active: &Active,
        seq: u64,
        text: &str,
    ) -> Result<bool> {
        let answered = self
            .toolbox()
            .questions()
            .answer(thread.id, text.to_owned())
            || lock(&active.decision)
                .take()
                .is_some_and(|tx| tx.send(Decision::Said(text.to_owned())).is_ok());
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
        if self.unqueue(thread_id) {
            self.take_back_unread(&thread).await?;
            return Ok((true, returned));
        }
        Ok((self.stop(thread_id), returned))
    }

    /// Take a message back out of the queue. `false` if it is not queued.
    pub async fn cancel_queued(&self, thread_id: i64, seq: u64) -> Result<bool> {
        let thread = self.thread(thread_id).await?;
        let l = self.lock_of(thread_id);
        let _g = l.lock().await;
        if self.queued(&thread, seq).await?.is_none() {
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
        let Some(q) = self.queued(&thread, seq).await? else {
            return Ok(false);
        };
        if let Some(active) = self.active(thread_id) {
            self.go_in_now(&thread, &active, &q).await?;
        } else {
            self.drain_queue(&thread, &[seq]).await?;
            self.start(&thread);
        }
        Ok(true)
    }

    /// The queued message goes in at once, as if it were sent so: a turn that only writes, and any turn for a
    /// command, is stopped and this runs next; a card is answered with it; a turn running tools reads it at its
    /// next step. For that it takes a new place in the queue, marked `now` (the new one is written first: cut off
    /// between the two, it is there twice rather than lost).
    async fn go_in_now(&self, thread: &Thread, active: &Active, q: &QueuedItem) -> Result<()> {
        if self.command(thread, &q.text, q.voice).await? != Mode::Plain {
            Self::run_first(active, q.seq);
            return Ok(());
        }
        let only_words = q.attachments.is_empty() && q.canvas.is_none();
        if only_words && self.answer_card(thread, active, q.seq, &q.text).await? {
            return Ok(());
        }
        if !in_loop(active) {
            Self::run_first(active, q.seq);
            return Ok(());
        }
        if !q.now {
            let mut body = q.body();
            body["now"] = json!(true);
            let again = thread_event(thread, "interject.queued", &body);
            Self::push_first(active, self.db().append(again).await?);
            let gone = json!({ "queue_seq": q.seq });
            self.db()
                .append(thread_event(thread, "interject.cancelled", &gone))
                .await?;
        }
        Ok(())
    }

    /// Stop the running turn and run the queued message `seq` next.
    fn run_first(active: &Active, seq: u64) {
        Self::push_first(active, seq);
        active.stop.send_replace(true);
    }

    async fn queued(&self, thread: &Thread, seq: u64) -> Result<Option<QueuedItem>> {
        let events = self.db().thread_interjections(thread.id).await?;
        Ok(queue_of(&events).into_iter().find(|q| q.seq == seq))
    }

    /// Turn the queued messages into `chat.user` events, the ones in `first`
    /// ahead of the rest, up to and with the first command: it decides the
    /// kind of the turn that reads them, and what waits behind it gets the
    /// next. Returns how many. The caller holds the thread's lock.
    pub(crate) async fn drain_queue(&self, thread: &Thread, first: &[u64]) -> Result<usize> {
        let events = self.db().thread_interjections(thread.id).await?;
        let mut queue = queue_of(&events);
        queue.sort_by_key(|q| {
            first
                .iter()
                .position(|s| *s == q.seq)
                .map_or((1, q.seq), |p| (0, p as u64))
        });
        let mut moved = 0;
        for q in &queue {
            let promoted =
                thread_event(thread, "interject.promoted", &json!({ "queue_seq": q.seq }));
            self.db().append(promoted).await?;
            let mut body = q.body();
            body["from_queue"] = json!(q.seq);
            let user = thread_event(thread, "chat.user", &body);
            self.db().append(user).await?;
            moved += 1;
            if self.command(thread, &q.text, q.voice).await? != Mode::Plain {
                break;
            }
        }
        Ok(moved)
    }
}
