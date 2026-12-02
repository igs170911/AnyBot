//! The agent handle: threads, reading messages, stopping.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use anybot_store::{Db, Event, NewEvent, Thread};
use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::watch;

use crate::cooldown::Cooldown;
use crate::error::{Error, Result};
use crate::gateway::Gateway;
use crate::manage::ForkInfo;
use crate::projection::{Item, QueuedItem, Status, project, queue_of};
use crate::slots::BotSlots;
use crate::slots::ThreadState;
use anybot_tools::Toolbox;

/// How long a model that failed is skipped.
const COOLDOWN: Duration = Duration::from_secs(600);

/// A running thread: its stop switch and the queued items to send first.
#[derive(Debug)]
pub(crate) struct Active {
    pub(crate) stop: watch::Sender<bool>,
    pub(crate) first: Mutex<Vec<u64>>,
    /// The turn the next turn replaces (a regenerate), used once.
    pub(crate) regen: Mutex<Option<i64>>,
    /// Where the user's answer to a pause card goes while the turn waits.
    pub(crate) decision: Mutex<Option<tokio::sync::oneshot::Sender<Decision>>>,
    /// Whether the turn has begun running tools: 「立刻插話」 is then read at
    /// the next step instead of stopping the turn.
    pub(crate) in_loop: std::sync::atomic::AtomicBool,
}

/// The user's answer to a pause card (the step limit or being stuck).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Go on (after the limit: another round of steps).
    Continue,
    /// End the turn.
    Stop,
    /// Go on with the n-th method the Bot proposed (from 0).
    Method(usize),
    /// Go on as the user says.
    Teach(String),
}

pub(crate) struct Inner {
    pub(crate) db: Db,
    pub(crate) gateway: Arc<dyn Gateway>,
    pub(crate) cooldown: Cooldown,
    pub(crate) tools: Toolbox,
    /// How long a pause card waits for an answer.
    pub(crate) pause_wait: Mutex<Duration>,
    active: Mutex<HashMap<i64, Arc<Active>>>,
    pub(crate) slots: Mutex<HashMap<i64, BotSlots>>,
    pub(crate) titling: Mutex<HashSet<i64>>,
    locks: Mutex<HashMap<i64, Arc<tokio::sync::Mutex<()>>>>,
}

/// Cheap to clone; shared by the HTTP handlers and the runner tasks.
#[derive(Clone)]
pub struct Agent {
    pub(crate) inner: Arc<Inner>,
}

/// One page of a thread for the chat view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MessagesPage {
    /// Conversation items, oldest first.
    pub items: Vec<Item>,
    /// Messages waiting for the running turn to end.
    pub queue: Vec<QueuedItem>,
    /// Whether a turn is running now.
    pub running: bool,
    /// Whether a message waits for a free slot of the Bot.
    pub queued: bool,
    /// Whether older items exist.
    pub has_more: bool,
    /// Pass as `before` to get the next older page.
    pub next_before: Option<u64>,
    /// Seq up to which the page is complete; live events after it are new.
    pub last_seq: u64,
    /// Messages copied from the thread this one was forked from; only
    /// sent with the oldest page.
    pub inherited: Vec<Item>,
    /// Where the thread was forked from, if it was.
    pub forked_from: Option<ForkInfo>,
    /// How far the asking device had read before this page (0 when the
    /// caller did not say which device); the server fills it in.
    pub read_seq: u64,
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests;

impl std::fmt::Debug for Agent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Agent")
    }
}

impl Agent {
    /// An agent working on `db`, calling models through `gateway`, with the
    /// built-in tools behind a gate that allows everything (tests).
    #[cfg(test)]
    pub fn new(db: Db, gateway: Arc<dyn Gateway>) -> Self {
        let open = Arc::new(anybot_tools::test_support::AllowAll);
        Self::with_toolbox(db, gateway, Toolbox::default().with_gate(open))
    }

    /// Like [`Agent::new`], with the tools and the gate in front of them
    /// chosen by the caller.
    pub fn with_toolbox(db: Db, gateway: Arc<dyn Gateway>, tools: Toolbox) -> Self {
        Self {
            inner: Arc::new(Inner {
                db,
                gateway,
                cooldown: Cooldown::new(COOLDOWN),
                tools,
                pause_wait: Mutex::new(crate::turn::PAUSE_WAIT),
                active: Mutex::new(HashMap::new()),
                slots: Mutex::new(HashMap::new()),
                titling: Mutex::new(HashSet::new()),
                locks: Mutex::new(HashMap::new()),
            }),
        }
    }

    /// The tools the Bot's loop can call, and the gate in front of them.
    pub fn toolbox(&self) -> &Toolbox {
        &self.inner.tools
    }

    pub(crate) fn db(&self) -> &Db {
        &self.inner.db
    }

    /// The lock that orders changes of one thread's queue and runner.
    pub(crate) fn lock_of(&self, thread_id: i64) -> Arc<tokio::sync::Mutex<()>> {
        lock(&self.inner.locks)
            .entry(thread_id)
            .or_default()
            .clone()
    }

    pub(crate) fn active(&self, thread_id: i64) -> Option<Arc<Active>> {
        lock(&self.inner.active).get(&thread_id).cloned()
    }

    /// Register a new runner for the thread; the caller holds its lock.
    pub(crate) fn activate(&self, thread_id: i64, regen: Option<i64>) -> Arc<Active> {
        let a = Arc::new(Active {
            stop: watch::channel(false).0,
            first: Mutex::new(Vec::new()),
            regen: Mutex::new(regen),
            decision: Mutex::new(None),
            in_loop: std::sync::atomic::AtomicBool::new(false),
        });
        lock(&self.inner.active).insert(thread_id, a.clone());
        a
    }

    /// Forget the runner, unless the thread already has a newer one.
    pub(crate) fn deactivate(&self, thread_id: i64, a: &Arc<Active>) {
        let removed = {
            let mut map = lock(&self.inner.active);
            let mine = map.get(&thread_id).is_some_and(|cur| Arc::ptr_eq(cur, a));
            if mine {
                map.remove(&thread_id);
            }
            mine
        };
        if removed {
            self.release(thread_id);
        }
    }

    /// Answer the pause card the thread's turn is waiting at. `false` if it
    /// is not waiting at one.
    pub fn decide(&self, thread_id: i64, decision: Decision) -> bool {
        let Some(active) = self.active(thread_id) else {
            return false;
        };
        let sender = lock(&active.decision).take();
        sender.is_some_and(|tx| tx.send(decision).is_ok())
    }

    /// Take the items promoted to the front of the queue.
    pub(crate) fn take_first(a: &Active) -> Vec<u64> {
        std::mem::take(&mut *lock(&a.first))
    }

    pub(crate) fn push_first(a: &Active, seq: u64) {
        lock(&a.first).push(seq);
    }

    /// The thread to open for a Bot: the one `device` looked at last if it
    /// still exists, else the latest, made on first use. A turn left open by
    /// a crash is closed. `None` if there is no such Bot.
    pub async fn open_thread(&self, bot_id: i64, device: Option<&str>) -> Result<Option<Thread>> {
        let last = match device {
            Some(d) => self.db().last_thread(d, bot_id).await?,
            None => None,
        };
        let found = match last {
            Some(t) => Some(t),
            None => self.db().thread_for_bot(bot_id).await?,
        };
        let Some(t) = found else {
            return Ok(None);
        };
        let l = self.lock_of(t.id);
        let _g = l.lock().await;
        if self.active(t.id).is_none() {
            self.recover(&t).await?;
        }
        Ok(Some(t))
    }

    /// One thread, or `NotFound`.
    pub async fn thread(&self, thread_id: i64) -> Result<Thread> {
        self.db()
            .get_thread(thread_id)
            .await?
            .filter(|t| t.deleted_ms.is_none())
            .ok_or(Error::NotFound)
    }

    /// Whether a turn of the thread is running.
    pub fn is_running(&self, thread_id: i64) -> bool {
        self.state_of(thread_id) == ThreadState::Running
    }

    /// Ask the running turn to stop, or take a waiting thread out of the
    /// line. `false` if nothing was running.
    pub fn stop(&self, thread_id: i64) -> bool {
        if self.unqueue(thread_id) {
            return true;
        }
        match self.active(thread_id) {
            Some(a) => {
                a.stop.send_replace(true);
                true
            }
            None => false,
        }
    }

    /// A page of the thread, ending before `before` (newest if `None`).
    /// Pages are cut at message boundaries; items are oldest first.
    pub async fn messages(
        &self,
        thread_id: i64,
        before: Option<u64>,
        limit: u32,
    ) -> Result<MessagesPage> {
        let thread = self.thread(thread_id).await?;
        // Sampled before the events are read: a runner is unregistered only
        // after its `turn.ended` is stored, so `running == false` here means
        // the events read below are complete. Sampling it afterwards could
        // pair a page that ends mid-turn with an already idle thread.
        let running = self.is_running(thread_id);
        let queued = self.is_waiting(thread_id);
        let db = self.db();
        let upto = db.thread_last_seq(thread_id).await?;
        let before = before.map_or(upto + 1, |b| b.min(upto + 1));
        // The page holds the newest `limit` messages (not events) before `before`.
        let limit = limit.max(1);
        let starts = db
            .thread_message_starts(thread_id, before, limit + 1)
            .await?;
        let keep = limit as usize;
        let (floor, has_more) = match starts.get(keep - 1) {
            Some(f) if starts.len() > keep => (*f, true),
            _ => (0, false),
        };
        let next_before = has_more.then_some(floor);
        let mut all = db.thread_range(thread_id, floor, before).await?;
        // Reactions made after the page's end still belong to its answers.
        all.extend(
            db.thread_events_of_kind(thread_id, "chat.reaction", before, upto)
                .await?,
        );
        let running_turns: Vec<i64> = project(&all)
            .iter()
            .filter_map(|i| match i {
                Item::Bot {
                    turn_id,
                    status: Status::Running,
                    ..
                } => Some(*turn_id),
                _ => None,
            })
            .collect();
        for turn in running_turns {
            all.extend(db.turn_deltas(thread_id, turn, upto).await?);
        }
        let inter: Vec<Event> = db
            .thread_interjections(thread_id)
            .await?
            .into_iter()
            .filter(|e| e.seq <= upto)
            .collect();
        let (inherited, forked_from) = if has_more {
            (Vec::new(), None)
        } else {
            self.inherited(&thread).await?
        };
        Ok(MessagesPage {
            inherited,
            forked_from,
            items: project(&all),
            queue: queue_of(&inter),
            running,
            queued,
            has_more,
            next_before,
            last_seq: upto,
            read_seq: 0,
        })
    }

    /// Close a turn that has no end because the server stopped. The caller
    /// holds the thread's lock and no runner is active.
    pub(crate) async fn recover(&self, thread: &Thread) -> Result<()> {
        let starts = self
            .db()
            .thread_events_of_kind(thread.id, "turn.started", 0, u64::MAX)
            .await?;
        let Some(started) = starts.last() else {
            return Ok(());
        };
        let ends = self
            .db()
            .thread_events_of_kind(thread.id, "turn.ended", started.seq, u64::MAX)
            .await?;
        if !ends.is_empty() {
            return Ok(());
        }
        let Some(turn) = started.data.turn_id else {
            return Ok(());
        };
        let partial: String = self
            .db()
            .turn_deltas(thread.id, turn, u64::MAX)
            .await?
            .iter()
            .filter_map(|e| serde_json::from_str::<Value>(&e.data.body).ok())
            .filter_map(|v| v.get("text").and_then(Value::as_str).map(str::to_owned))
            .collect();
        if !partial.is_empty() {
            self.note(
                thread,
                turn,
                "text.done",
                json!({ "text": partial, "interrupted": true }),
            )
            .await?;
        }
        let steps = self
            .db()
            .thread_range(thread.id, started.seq, u64::MAX)
            .await?
            .into_iter()
            .filter(|e| e.data.turn_id == Some(turn))
            .collect::<Vec<_>>();
        let resume = unfinished_tools(&steps);
        let had_steps = steps.iter().any(|e| e.data.kind == "step.model");
        let body = json!({
            "reason": if had_steps { "interrupted" } else { "failed" },
            "error_kind": "interrupted",
            "message": anybot_core::coded("restart_interrupted", &[]),
            "resume": resume,
            "usage": {},
        });
        self.note(thread, turn, "turn.ended", body).await?;
        Ok(())
    }

    /// Append an event of a turn.
    pub(crate) async fn note(
        &self,
        thread: &Thread,
        turn: i64,
        kind: &str,
        body: Value,
    ) -> Result<u64> {
        self.note_at(thread, turn, None, kind, body).await
    }

    /// Append an event of a turn, with the step it belongs to.
    pub(crate) async fn note_at(
        &self,
        thread: &Thread,
        turn: i64,
        step: Option<u32>,
        kind: &str,
        body: Value,
    ) -> Result<u64> {
        let mut e = NewEvent::new(kind, "bot", body.to_string());
        e.bot_id = Some(thread.bot_id);
        e.thread_id = Some(thread.id);
        e.turn_id = Some(turn);
        e.step = step.map(i64::from);
        Ok(self.db().append(e).await?)
    }
}

/// The tools of a turn that were asked for but did not finish: whether each
/// may have run (it had started) or did not run at all.
fn unfinished_tools(events: &[Event]) -> Vec<Value> {
    let body = |e: &Event| serde_json::from_str::<Value>(&e.data.body).unwrap_or(Value::Null);
    let id = |e: &Event| {
        body(e)
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let has = |kind: &str, want: &str| events.iter().any(|e| e.data.kind == kind && id(e) == want);
    events
        .iter()
        .filter(|e| e.data.kind == "tool.call")
        .filter(|e| !has("tool.finished", &id(e)))
        .map(|e| {
            let state = if has("tool.started", &id(e)) {
                "maybe"
            } else {
                "not_run"
            };
            let name = body(e)
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            json!({ "name": name, "state": state })
        })
        .collect()
}
