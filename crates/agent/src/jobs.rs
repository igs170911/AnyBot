//! Background commands in the conversation (#292): the notice the model gets
//! after its next tool results when one ended, and waking an idle Bot for it.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use anybot_store::{Event, NewEvent, Thread};
use serde_json::{Value, json};

use crate::agent::Agent;
use crate::error::Result;

/// `by` of a `job.ended` whose command ended with the program that ran it.
const LOST: &str = "restart";
/// Times in a row the Bot is woken for commands that were only lost.
const LOST_IN_A_ROW: usize = 2;

/// What the model is told about background commands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Notice {
    pub text: String,
    /// The `job.ended` events it tells about.
    pub seqs: Vec<u64>,
    /// Ended on their own (not stopped by the user): worth waking the Bot.
    pub ended: Vec<(u64, i64)>,
    /// Some ended with the program that ran them.
    pub lost: bool,
}

fn body(e: &Event) -> Value {
    serde_json::from_str(&e.data.body).unwrap_or(Value::Null)
}

fn command(b: &Value) -> (u64, String) {
    let id = b.get("id").and_then(Value::as_u64).unwrap_or(0);
    let cmd = b.get("command").and_then(Value::as_str).unwrap_or("");
    (id, cmd.to_owned())
}

/// What tells a background command that still runs from one that ended with the program that ran it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Runs {
    /// When this run of AnyBot began.
    pub born_ms: i64,
    /// The machines there are.
    pub machines: Vec<i64>,
}

impl Runs {
    /// Whether the command of `started`, which has no end in the log, is gone. One of a hand runs on whatever happens
    /// here: the hand tells when it ended, also when the hand itself restarted (INV-job-2).
    fn gone(&self, started: &Event) -> bool {
        match body(started).get("machine").and_then(Value::as_i64) {
            Some(m) => !self.machines.contains(&m),
            None => started.at_ms < self.born_ms,
        }
    }
}

/// The background commands still running, as `(id, command)`.
pub(crate) fn running(events: &[Event], runs: &Runs) -> Vec<(u64, String)> {
    unended_starts(events, runs, false)
        .iter()
        .map(|e| command(&body(e)))
        .collect()
}

/// Whether `events` has at least one running non-interactive background command
/// (one that will exit on its own and emit `job.ended`).
pub(crate) fn has_auto_wake_job(events: &[Event], runs: &Runs) -> bool {
    unended_starts(events, runs, false)
        .into_iter()
        .any(|e| !interactive(e))
}

fn interactive(started: &Event) -> bool {
    body(started).get("interactive").and_then(Value::as_bool) == Some(true)
}

/// The `job.started` events of the commands that have no end: the ones still running, or with `gone` the others.
fn unended_starts<'a>(events: &'a [Event], runs: &Runs, gone: bool) -> Vec<&'a Event> {
    let ended: HashSet<u64> = events
        .iter()
        .filter(|e| e.data.kind == "job.ended")
        .filter_map(|e| body(e).get("started_seq")?.as_u64())
        .collect();
    events
        .iter()
        .filter(|e| e.data.kind == "job.started" && !ended.contains(&e.seq))
        .filter(|e| runs.gone(e) == gone)
        .collect()
}

/// The notice for the `job.ended` events not told yet (`events` holds the
/// thread's `job.*` and `loop.hint` events, oldest first).
pub(crate) fn notice(events: &[Event], runs: &Runs) -> Option<Notice> {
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
    let mut lost = false;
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
            Some(LOST) => {
                lost = true;
                if awaited(events, e, &b) {
                    ended.push((id, code));
                }
                crate::words::job_lost(id, &cmd)
            }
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
    let running = running(events, runs);
    if !running.is_empty() {
        lines.push(crate::words::jobs_running(&running));
    }
    Some(Notice {
        text: lines.join("\n"),
        seqs,
        ended,
        lost,
    })
}

/// Whether someone may still wait for the command that `ended` says was lost: it would have ended by itself, and it
/// was begun not long before.
fn awaited(events: &[Event], ended: &Event, b: &Value) -> bool {
    let of = b.get("started_seq").and_then(Value::as_u64);
    events
        .iter()
        .find(|s| s.data.kind == "job.started" && Some(s.seq) == of)
        .is_some_and(|s| !interactive(s) && ended.at_ms - s.at_ms <= crate::RESUME_WITHIN_MS)
}

/// How many times since the person last wrote (`said`) the Bot was told only of commands that were lost: a command
/// that takes AnyBot down with it must not be started again for ever.
fn lost_in_a_row(events: &[Event], said: u64) -> usize {
    let lost: HashSet<u64> = events
        .iter()
        .filter(|e| e.data.kind == "job.ended" && body(e)["by"] == LOST)
        .map(|e| e.seq)
        .collect();
    events
        .iter()
        .filter(|e| e.data.kind == "loop.hint" && e.seq > said)
        .filter_map(|e| serde_json::from_value::<Vec<u64>>(body(e)["jobs"].clone()).ok())
        .rev()
        .take_while(|seqs| !seqs.is_empty() && seqs.iter().all(|s| lost.contains(s)))
        .count()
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
        Ok(notice(&events, &self.runs().await?))
    }

    async fn runs(&self) -> Result<Runs> {
        let machines = self.db().list_machines().await?;
        Ok(Runs {
            born_ms: self.inner.born_ms,
            machines: machines.into_iter().map(|m| m.id).collect(),
        })
    }

    /// Whether `thread_id` has a running non-interactive background command that will auto-wake on exit.
    pub(crate) async fn has_auto_wake_job(&self, thread_id: i64) -> Result<bool> {
        let events = self.job_events(thread_id).await?;
        Ok(has_auto_wake_job(&events, &self.runs().await?))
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
        let running = running(&events, &self.runs().await?);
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
        self.tell_ended_jobs(thread, true).await
    }

    /// [`Agent::note_ended_jobs`]; unless it `may_wake`, the Bot only finds the lost ones told at its next turn.
    pub(crate) async fn tell_ended_jobs(&self, thread: &Thread, may_wake: bool) -> Result<bool> {
        let Some(n) = self.job_notice(thread.id).await? else {
            return Ok(false);
        };
        let wakes = may_wake && !n.ended.is_empty();
        if !wakes || (n.lost && self.lost_again(thread.id, &n).await?) {
            if n.lost {
                let hint = json!({ "text": n.text, "jobs": n.seqs });
                self.append_for(thread, "loop.hint", &hint).await?;
            }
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

    /// Whether `n` is one more time in a row that commands were only lost.
    async fn lost_again(&self, thread_id: i64, n: &Notice) -> Result<bool> {
        let events = self.job_events(thread_id).await?;
        let only_lost = events
            .iter()
            .filter(|e| n.seqs.contains(&e.seq))
            .all(|e| body(e)["by"] == LOST);
        let said = self.db().last_user_seq(thread_id).await?.unwrap_or(0);
        Ok(only_lost && lost_in_a_row(&events, said) >= LOST_IN_A_ROW)
    }

    /// After a crash (FR-loop-18): tell the model its last turn was cut
    /// short, with the background commands that ended with the server, which
    /// are closed in the log so they are not listed again.
    pub(crate) async fn note_interrupted(&self, thread: &Thread) -> Result<()> {
        let (seqs, list): (Vec<u64>, Vec<_>) =
            self.end_lost_jobs(thread).await?.into_iter().unzip();
        let text = crate::words::interrupted_note(&list);
        let hint = json!({ "text": text, "jobs": seqs });
        self.append_for(thread, "loop.hint", &hint).await?;
        Ok(())
    }

    /// Close in the log the background commands that ended with the AnyBot that ran them: the seq of each end, and
    /// which command. The caller holds the thread's lock, so whoever watches for ends finds these told.
    pub(crate) async fn end_lost_jobs(&self, thread: &Thread) -> Result<Vec<(u64, (u64, String))>> {
        let events = self.job_events(thread.id).await?;
        let mut ended = Vec::new();
        for started in unended_starts(&events, &self.runs().await?, true) {
            let seq = self.db().end_lost_job(started).await?;
            ended.push((seq, command(&body(started))));
        }
        Ok(ended)
    }

    /// The threads [`Agent::end_lost_jobs`] has something to close in.
    pub(crate) async fn threads_with_lost_jobs(&self) -> Result<Vec<i64>> {
        let runs = self.runs().await?;
        let open = self.db().unended_jobs(i64::MAX).await?;
        Ok(open
            .iter()
            .filter(|e| runs.gone(e))
            .filter_map(|e| e.data.thread_id)
            .collect())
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
    pub fn watch_jobs(&self) {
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
