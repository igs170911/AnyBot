//! Coming back by itself, so work does not stay where it stopped: a turn that failed because the model service was
//! away is tried again after a while, and a Bot that planned a look (`wait` with a long time) gets a turn when the time
//! comes. Only times are kept while waiting, so it costs no tokens; both are limited (`anybot_core::limits`).

use std::time::Duration;

use anybot_core::limits::{FOLLOW_FLOW_TRIES, FOLLOW_QUOTA_MINUTES, FOLLOW_RETRY_MINUTES};
use anybot_store::{Event, Follow, Thread};
use serde_json::{Value, json};

use crate::agent::{Agent, now_ms};
use crate::error::{Error, Result};
use crate::interject::thread_event;

/// The longest sleep: a computer that slept has other ideas of how much time went by.
const LOOK_EVERY_MS: i64 = 60_000;

/// How long to wait before try `done + 1` after a failure of this kind; `None` when trying again does not help. A
/// workflow that waits for the answer (`waited`) holds up its later runs, so it only gets the short ones.
fn retry_minutes(error_kind: &str, done: usize, waited: bool) -> Option<i64> {
    match error_kind {
        "temporary" | "unreachable" if waited && done >= FOLLOW_FLOW_TRIES => None,
        "quota_exceeded" if waited => None,
        "temporary" | "unreachable" => FOLLOW_RETRY_MINUTES.get(done).copied(),
        "quota_exceeded" => FOLLOW_QUOTA_MINUTES.get(done).copied(),
        _ => None,
    }
}

fn body(e: &Event) -> Value {
    serde_json::from_str(&e.data.body).unwrap_or(Value::Null)
}

impl Agent {
    async fn follow_event(&self, thread: &Thread, kind: &str, b: &Value) -> Result<()> {
        let mut e = thread_event(thread, kind, b);
        e.actor = "bot".into();
        self.db().append(e).await?;
        Ok(())
    }

    /// The person (or the workflow it works for) stopped an idle conversation: it does not come back by itself.
    pub(crate) fn call_off(&self, thread_id: i64) {
        let agent = self.clone();
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        handle.spawn(async move {
            let l = agent.lock_of(thread_id);
            let _g = l.lock().await;
            if let Err(e) = agent.end_follows(thread_id).await {
                eprintln!("thread {thread_id} could not be kept from coming back: {e}");
            }
        });
    }

    /// End every time the conversation would come back at. The caller holds its lock.
    async fn end_follows(&self, thread_id: i64) -> Result<()> {
        for f in self.db().pending_follows().await? {
            if f.thread_id == thread_id {
                let thread = self.thread(thread_id).await?;
                let b = json!({ "why": f.why, "by": "user" });
                self.follow_event(&thread, "follow.ended", &b).await?;
            }
        }
        Ok(())
    }

    /// Whether the Bot planned to come back to the conversation.
    pub(crate) async fn comes_back(&self, thread_id: i64) -> Result<bool> {
        let open = self.db().pending_follows().await?;
        Ok(open
            .iter()
            .any(|f| f.thread_id == thread_id && f.why == "check"))
    }

    /// The conversation goes idle after its turns: one that failed is tried again later or given to the person; a
    /// person who stopped it (`stopped`) does not want it to come back either. The caller holds the thread's lock.
    pub(crate) async fn plan_follow(&self, thread: &Thread, stopped: bool) -> Result<()> {
        if stopped {
            self.end_follows(thread.id).await?;
        }
        let ends = self
            .db()
            .thread_events_of_kind(thread.id, "turn.ended", 0, u64::MAX)
            .await?;
        let Some(end) = ends.last().map(body) else {
            return Ok(());
        };
        // the Bot that asked reads the failure itself
        if end["reason"] == "failed" && !self.db().asked_by_a_bot(thread.id).await? {
            self.after_failure(thread, &ends, &end).await?;
        }
        self.inner.follow_poke.notify_one();
        Ok(())
    }

    async fn after_failure(&self, thread: &Thread, ends: &[Event], end: &Value) -> Result<()> {
        let since = ends
            .iter()
            .rev()
            .find(|e| body(e)["reason"] == "done")
            .map_or(0, |e| e.seq)
            .max(self.db().last_user_seq(thread.id).await?.unwrap_or(0));
        let done = self.db().follows_set(thread.id, "retry", since).await?;
        let kind = end["error_kind"].as_str().unwrap_or_default();
        // which member of a group failed is not known here, so the person says who goes on
        let group = self
            .db()
            .get_bot(thread.bot_id)
            .await?
            .is_some_and(|b| b.kind == "group");
        let waited = self.db().thread_in_flow(thread.id).await?;
        let Some(min) = retry_minutes(kind, done, waited).filter(|_| !group) else {
            let b = json!({ "message": end["message"].as_str().unwrap_or_default() });
            return self.follow_event(thread, "follow.gave_up", &b).await;
        };
        let due = now_ms() + min * 60_000;
        let set = json!({ "why": "retry", "due_ms": due });
        self.follow_event(thread, "follow.set", &set).await?;
        let text = anybot_core::coded(
            "follow_retry",
            &[("min", &min.to_string()), ("n", &(done + 1).to_string())],
        );
        self.follow_event(thread, "chat.notice", &json!({ "text": text }))
            .await
    }

    /// Whether another try of the conversation's failed turn is planned (a workflow's card waits for it).
    pub(crate) async fn tries_again(&self, thread_id: i64) -> Result<bool> {
        let open = self.db().pending_follows().await?;
        Ok(open
            .iter()
            .any(|f| f.thread_id == thread_id && f.why == "retry"))
    }

    /// Come back to every conversation whose time is there at `now`; the time of the next one.
    pub(crate) async fn follow_due(&self, now: i64) -> Result<Option<i64>> {
        let mut next = None;
        for f in self.db().pending_follows().await? {
            if f.due_ms > now {
                next = Some(f.due_ms);
                break;
            }
            // one conversation that cannot go on does not keep the others waiting
            match self.come_back(&f).await {
                Ok(()) | Err(Error::NotFound) => {}
                Err(e) => eprintln!("thread {} could not come back: {e}", f.thread_id),
            }
        }
        Ok(next)
    }

    /// Begin the turn of `f`, unless one runs: it is looked at again a little later.
    async fn come_back(&self, f: &Follow) -> Result<()> {
        let l = self.lock_of(f.thread_id);
        let _g = l.lock().await;
        // what was written or called off while this waited for the lock counts
        let open = self.db().pending_follows().await?;
        if self.active(f.thread_id).is_some() || !open.contains(f) {
            return Ok(());
        }
        self.ensure_writable()?;
        let thread = self.thread(f.thread_id).await?;
        let over = json!({ "why": f.why, "by": "due" });
        self.follow_event(&thread, "follow.ended", &over).await?;
        if f.why == "retry" {
            return self.try_again(&thread).await;
        }
        let took = crate::words::took(u64::try_from((now_ms() - f.set_ms) / 1000).unwrap_or(0));
        let hint = json!({ "text": crate::words::follow_back(&took) });
        self.follow_event(&thread, "loop.hint", &hint).await?;
        let text = anybot_core::coded("follow_back", &[]);
        self.follow_event(&thread, "chat.notice", &json!({ "text": text }))
            .await?;
        self.start(&thread);
        Ok(())
    }

    /// Run the failed turn again: one that had worked goes on from there, one that had not is simply answered anew.
    async fn try_again(&self, thread: &Thread) -> Result<()> {
        let ends = self
            .db()
            .thread_events_of_kind(thread.id, "turn.ended", 0, u64::MAX)
            .await?;
        let Some(turn) = ends.last().and_then(|e| e.data.turn_id) else {
            return Ok(());
        };
        let steps = self
            .db()
            .thread_events_of_kind(thread.id, "step.model", 0, u64::MAX)
            .await?;
        if !steps.iter().any(|e| e.data.turn_id == Some(turn)) {
            self.start_with(thread, Some(turn));
            return Ok(());
        }
        let hint = json!({ "text": crate::words::FOLLOW_AGAIN });
        self.follow_event(thread, "loop.hint", &hint).await?;
        self.start(thread);
        Ok(())
    }

    /// Come back to conversations when their time comes, until AnyBot stops. Start it after
    /// [`Agent::resume_interrupted`], which goes on with what a restart cut off.
    pub async fn follow_up(self) {
        loop {
            let now = now_ms();
            let next = match self.follow_due(now).await {
                Ok(n) => n,
                Err(e) => {
                    eprintln!("coming back to conversations failed: {e}");
                    None
                }
            };
            let wait = next.map_or(LOOK_EVERY_MS, |t| (t - now).clamp(0, LOOK_EVERY_MS));
            let wait = Duration::from_millis(u64::try_from(wait).unwrap_or(0));
            tokio::select! {
                () = tokio::time::sleep(wait) => {}
                () = self.inner.follow_poke.notified() => {}
            }
        }
    }
}

#[cfg(test)]
mod tests;
