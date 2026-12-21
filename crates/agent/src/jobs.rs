//! Background commands in the conversation (#292): the notice the model gets
//! after its next tool results when one ended, and waking an idle Bot for it.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use anybot_store::{Event, NewEvent, Thread};
use serde_json::{Value, json};

use crate::agent::Agent;
use crate::error::Result;

/// What the model is told about background commands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Notice {
    pub text: String,
    /// The `job.ended` events it tells about.
    pub seqs: Vec<u64>,
    /// Ended on their own (not stopped by the user): worth waking the Bot.
    pub ended: Vec<(u64, i64)>,
}

fn body(e: &Event) -> Value {
    serde_json::from_str(&e.data.body).unwrap_or(Value::Null)
}

fn command(b: &Value) -> (u64, String) {
    let id = b.get("id").and_then(Value::as_u64).unwrap_or(0);
    let cmd = b.get("command").and_then(Value::as_str).unwrap_or("");
    (id, cmd.to_owned())
}

/// The background commands started since `born_ms` (this run of AnyBot)
/// that have not ended, as `(id, command)`; with `before`, the ones started
/// before it instead (they ended with the server that ran them).
pub(crate) fn unended(events: &[Event], born_ms: i64, before: bool) -> Vec<(u64, String)> {
    unended_starts(events, born_ms, before)
        .iter()
        .map(|e| command(&body(e)))
        .collect()
}

/// Whether `events` has at least one running non-interactive background command
/// from this run of AnyBot (one that will exit on its own and emit `job.ended`).
pub(crate) fn has_auto_wake_job(events: &[Event], born_ms: i64) -> bool {
    unended_starts(events, born_ms, false)
        .into_iter()
        .any(|e| body(e).get("interactive").and_then(Value::as_bool) != Some(true))
}

/// The `job.started` events of [`unended`].
fn unended_starts(events: &[Event], born_ms: i64, before: bool) -> Vec<&Event> {
    let ended: HashSet<u64> = events
        .iter()
        .filter(|e| e.data.kind == "job.ended")
        .filter_map(|e| body(e).get("started_seq")?.as_u64())
        .collect();
    events
        .iter()
        .filter(|e| e.data.kind == "job.started" && !ended.contains(&e.seq))
        .filter(|e| (e.at_ms < born_ms) == before)
        .collect()
}

/// The notice for the `job.ended` events not told yet (`events` holds the
/// thread's `job.*` and `loop.hint` events, oldest first).
pub(crate) fn notice(events: &[Event], born_ms: i64) -> Option<Notice> {
    let told: HashSet<u64> = events
        .iter()
        .filter(|e| e.data.kind == "loop.hint")
        .filter_map(|e| body(e).get("jobs").cloned())
        .filter_map(|v| serde_json::from_value::<Vec<u64>>(v).ok())
        .flatten()
        .collect();
    let mut lines = Vec::new();
    let mut seqs = Vec::new();
    let mut ended = Vec::new();
    for e in events.iter().filter(|e| e.data.kind == "job.ended") {
        let b = body(e);
        let by = b.get("by").and_then(Value::as_str);
        if told.contains(&e.seq) || by == Some("bot") {
            continue;
        }
        let (id, cmd) = command(&b);
        let code = b.get("exit").and_then(Value::as_i64).unwrap_or(-1);
        let secs = b.get("secs").and_then(Value::as_u64).unwrap_or(0);
        let tail = b.get("tail").and_then(Value::as_str).unwrap_or("");
        lines.push(match by {
            Some(_) => crate::words::job_stopped_by_user(id, &cmd),
            None => {
                ended.push((id, code));
                crate::words::job_ended(id, code, secs, &cmd, tail)
            }
        });
        seqs.push(e.seq);
    }
    if seqs.is_empty() {
        return None;
    }
    let running = unended(events, born_ms, false);
    if !running.is_empty() {
        lines.push(crate::words::jobs_running(&running));
    }
    Some(Notice {
        text: lines.join("\n"),
        seqs,
        ended,
    })
}

impl Agent {
    /// The thread's `job.*` and `loop.hint` events, oldest first.
    pub(crate) async fn job_events(&self, thread_id: i64) -> Result<Vec<Event>> {
        let mut all = Vec::new();
        for kind in ["job.started", "job.ended", "loop.hint"] {
            let got = self
                .db()
                .thread_events_of_kind(thread_id, kind, 0, u64::MAX)
                .await?;
            all.extend(got);
        }
        all.sort_by_key(|e| e.seq);
        Ok(all)
    }

    /// The notice about background commands that ended and were not told yet.
    pub(crate) async fn job_notice(&self, thread_id: i64) -> Result<Option<Notice>> {
        let events = self.job_events(thread_id).await?;
        Ok(notice(&events, self.inner.born_ms))
    }

    /// Whether `thread_id` has a running non-interactive background command that will auto-wake on exit.
    pub(crate) async fn has_auto_wake_job(&self, thread_id: i64) -> Result<bool> {
        let events = self.job_events(thread_id).await?;
        Ok(has_auto_wake_job(&events, self.inner.born_ms))
    }

    /// What is going on now, to put back after a summary (#293): the Bot's
    /// work notes word for word (#283, FR-loop-11), then the background
    /// commands still running.
    pub(crate) async fn live_state(&self, thread_id: i64) -> Result<Option<String>> {
        let mut parts = Vec::new();
        if let Some(notes) = self.work_notes(thread_id).await? {
            parts.push(crate::words::work_notes(&notes));
        }
        let events = self.job_events(thread_id).await?;
        let running = unended(&events, self.inner.born_ms, false);
        if !running.is_empty() {
            parts.push(crate::words::jobs_running(&running));
        }
        Ok((!parts.is_empty()).then(|| parts.join("\n\n")))
    }

    /// The thread's latest work notes, if any (FR-thr-1).
    pub(crate) async fn work_notes(&self, thread_id: i64) -> Result<Option<String>> {
        let kind = anybot_tools::NOTES_EVENT;
        let got = self
            .db()
            .thread_events_of_kind(thread_id, kind, 0, u64::MAX)
            .await?;
        Ok(got.last().and_then(|e| anybot_tools::notes_text(&body(e))))
    }

    /// Between turns: when a background command ended on its own, tell the
    /// Bot and the chat. Returns whether a turn should run for it. The caller
    /// holds the thread's lock.
    pub(crate) async fn note_ended_jobs(&self, thread: &Thread) -> Result<bool> {
        let Some(n) = self.job_notice(thread.id).await? else {
            return Ok(false);
        };
        if n.ended.is_empty() {
            return Ok(false);
        }
        let text = format!("{}\n{}", n.text, crate::words::JOB_WAKE_FOLLOWUP);
        let hint = json!({ "text": text, "jobs": n.seqs });
        self.append_for(thread, "loop.hint", &hint).await?;
        for (id, code) in n.ended {
            let text = anybot_core::coded(
                "job_ended_wake",
                &[("id", &id.to_string()), ("exit", &code.to_string())],
            );
            self.append_for(thread, "chat.notice", &json!({ "text": text }))
                .await?;
        }
        Ok(true)
    }

    /// After a crash (FR-loop-18): tell the model its last turn was cut
    /// short, with the background commands that ended with the server, which
    /// are closed in the log so they are not listed again.
    pub(crate) async fn note_interrupted(&self, thread: &Thread) -> Result<()> {
        let events = self.job_events(thread.id).await?;
        let gone: Vec<(u64, Value)> = unended_starts(&events, self.inner.born_ms, true)
            .into_iter()
            .map(|e| (e.seq, body(e)))
            .collect();
        let mut seqs = Vec::new();
        let mut list = Vec::new();
        for (seq, b) in gone {
            let (id, cmd) = command(&b);
            let end = json!({ "id": id, "command": cmd, "exit": -1, "secs": 0, "by": "restart", "started_seq": seq });
            seqs.push(self.append_for(thread, "job.ended", &end).await?);
            list.push((id, cmd));
        }
        let text = crate::words::interrupted_note(&list);
        let hint = json!({ "text": text, "jobs": seqs });
        self.append_for(thread, "loop.hint", &hint).await?;
        Ok(())
    }

    /// Append an event of the thread that belongs to no turn.
    async fn append_for(&self, thread: &Thread, kind: &str, body: &Value) -> Result<u64> {
        let mut e = NewEvent::new(kind, "bot", body.to_string());
        e.bot_id = Some(thread.bot_id);
        e.thread_id = Some(thread.id);
        Ok(self.db().append(e).await?)
    }

    /// Wake the thread's Bot if it is idle and a background command of it
    /// ended on its own; a running turn hears of it after its next tools.
    async fn wake_for_jobs(&self, thread_id: i64) -> Result<()> {
        let l = self.lock_of(thread_id);
        let _g = l.lock().await;
        if self.active(thread_id).is_some() {
            return Ok(());
        }
        let Ok(thread) = self.thread(thread_id).await else {
            return Ok(());
        };
        if self.note_ended_jobs(&thread).await? {
            self.start(&thread);
        }
        Ok(())
    }

    /// Start, once, the task that watches for background commands ending.
    pub(crate) fn watch_jobs(&self) {
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        if self.inner.watching.swap(true, Ordering::Relaxed) {
            return;
        }
        let db = self.db().clone();
        let weak = Arc::downgrade(&self.inner);
        let mut rx = db.subscribe();
        handle.spawn(async move {
            let mut last = db.tail_seq().await.unwrap_or(0);
            loop {
                if let Err(tokio::sync::broadcast::error::RecvError::Closed) = rx.recv().await {
                    return;
                }
                let Some(inner) = weak.upgrade() else { return };
                let agent = Agent { inner };
                while let Ok(events) = db.read_since(last, 1000).await {
                    let Some(newest) = events.last().map(|e| e.seq) else {
                        break;
                    };
                    for e in events {
                        if let (true, Some(t)) = (e.data.kind == "job.ended", e.data.thread_id)
                            && let Err(err) = agent.wake_for_jobs(t).await
                        {
                            eprintln!("background notice failed: {err}");
                        }
                    }
                    last = newest;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests;
