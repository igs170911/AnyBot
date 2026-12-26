//! The agent handle: threads, reading messages, stopping.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use anybot_store::{Db, NewEvent, Thread};
use serde_json::Value;
use tokio::sync::watch;

use crate::cooldown::Cooldown;
use crate::error::{Error, Result};
use crate::gateway::Gateway;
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
    /// Turns `true` when the runner is over (a Bot that waits for this
    /// thread's answer, `ask_bot`, reads it).
    pub(crate) ended: watch::Sender<bool>,
}

/// The user's answer to a card: the step limit, being stuck, or the Bot's question.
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
    /// The user's answer to the Bot's question card (`ask_user`).
    Answer(String),
    /// Go on; what the user wrote while the card waited, already stored as their message.
    Said(String),
}

pub(crate) struct Inner {
    pub(crate) db: Db,
    pub(crate) gateway: Arc<dyn Gateway>,
    pub(crate) cooldown: Cooldown,
    pub(crate) tools: Toolbox,
    /// How long a pause card waits for an answer.
    pub(crate) pause_wait: Mutex<Duration>,
    /// The loop's internal values (tests make them small).
    pub(crate) tuning: Mutex<crate::looping::Tuning>,
    active: Mutex<HashMap<i64, Arc<Active>>>,
    pub(crate) slots: Mutex<HashMap<i64, BotSlots>>,
    pub(crate) titling: Mutex<HashSet<i64>>,
    locks: Mutex<HashMap<i64, Arc<tokio::sync::Mutex<()>>>>,
    /// When this agent was made: background commands started before it
    /// ended with the server that ran them.
    pub(crate) born_ms: i64,
    /// Whether the task that watches background commands runs.
    pub(crate) watching: std::sync::atomic::AtomicBool,
    /// Told when a time to come back may have been set, so [`Agent::follow_up`] looks again.
    pub(crate) follow_poke: tokio::sync::Notify,
    /// Set at start until the cut-off work went on (#561): opening a conversation then leaves its cut-off turn for
    /// the resume, which would find nothing to go on with if the page closed it first.
    pub(crate) holding: std::sync::atomic::AtomicBool,
    /// How many helpers of the Bots work at once, all of them together.
    pub(crate) helpers: tokio::sync::Semaphore,
    /// Fills the sections of the prompt other crates own (skills, memory).
    pub(crate) context: Arc<dyn anybot_tools::PromptContext>,
    /// The memory's background tidying of conversations.
    pub(crate) curator: Arc<dyn anybot_tools::Curator>,
    /// What a model that sees said of a picture, by conversation and the picture's hash: described once (#586).
    pub(crate) described: Mutex<HashMap<(i64, u64), String>>,
    /// The chat view of the threads opened lately, brought up to date with only the new events.
    pub(crate) views: crate::projection::Views,
    /// The last prompt each conversation logged, for the next turn's first step to build on.
    pub(crate) prompts: Mutex<HashMap<i64, crate::turn::Logged>>,
    /// The summaries still being written when the turn that began them ended, by conversation: the next turn takes it.
    pub(crate) summaries: Mutex<HashMap<i64, crate::turn::Coming>>,
}

/// Cheap to clone; shared by the HTTP handlers and the runner tasks.
#[derive(Clone)]
pub struct Agent {
    pub(crate) inner: Arc<Inner>,
}

pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

mod pages;
#[cfg(test)]
mod pages_tests;
mod recover;

pub use pages::MessagesPage;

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

    /// Single questions to a Bot's own models, through the same gateway as its turns.
    pub fn asker(&self) -> crate::GatewayAsk {
        crate::GatewayAsk::new(self.inner.db.clone(), self.inner.gateway.clone())
    }

    /// Like `Agent::new`, with the tools and the gate in front of them
    /// chosen by the caller.
    pub fn with_toolbox(db: Db, gateway: Arc<dyn Gateway>, tools: Toolbox) -> Self {
        Self {
            inner: Arc::new(Inner {
                db,
                gateway,
                cooldown: Cooldown::new(COOLDOWN),
                tools,
                pause_wait: Mutex::new(crate::turn::PAUSE_WAIT),
                tuning: Mutex::new(crate::looping::Tuning::default()),
                active: Mutex::new(HashMap::new()),
                slots: Mutex::new(HashMap::new()),
                titling: Mutex::new(HashSet::new()),
                locks: Mutex::new(HashMap::new()),
                born_ms: now_ms(),
                watching: std::sync::atomic::AtomicBool::new(false),
                follow_poke: tokio::sync::Notify::new(),
                holding: std::sync::atomic::AtomicBool::new(false),
                helpers: tokio::sync::Semaphore::new(crate::delegate::MAX_HELPERS),
                context: Arc::new(anybot_tools::NoContext),
                curator: Arc::new(anybot_tools::NoCurator),
                described: Mutex::new(HashMap::new()),
                views: crate::projection::Views::default(),
                prompts: Mutex::new(HashMap::new()),
                summaries: Mutex::new(HashMap::new()),
            }),
        }
    }

    /// Fill the skill list (and later the memory) of the prompt from `context`.
    /// Call it right after making the agent, before it is cloned.
    #[must_use]
    pub fn with_prompt_context(mut self, context: Arc<dyn anybot_tools::PromptContext>) -> Self {
        if let Some(inner) = Arc::get_mut(&mut self.inner) {
            inner.context = context;
        }
        self
    }

    /// Tell `curator` when a turn ends and before a conversation is summarised
    /// (the memory's background tidying). Call it right after making the agent.
    #[must_use]
    pub fn with_curator(mut self, curator: Arc<dyn anybot_tools::Curator>) -> Self {
        if let Some(inner) = Arc::get_mut(&mut self.inner) {
            inner.curator = curator;
        }
        self
    }

    /// The tools the Bot's loop can call, and the gate in front of them.
    pub fn toolbox(&self) -> &Toolbox {
        &self.inner.tools
    }

    pub(crate) fn tuning(&self) -> crate::looping::Tuning {
        *lock(&self.inner.tuning)
    }

    pub(crate) fn context(&self) -> &Arc<dyn anybot_tools::PromptContext> {
        &self.inner.context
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

    /// The threads that run or wait for a turn.
    pub(crate) fn active_ids(&self) -> Vec<i64> {
        lock(&self.inner.active).keys().copied().collect()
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
            ended: watch::channel(false).0,
        });
        lock(&self.inner.active).insert(thread_id, a.clone());
        a
    }

    /// Forget the runner, unless the thread already has a newer one.
    pub(crate) fn deactivate(&self, thread_id: i64, a: &Arc<Active>) {
        a.ended.send_replace(true);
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

    /// Answer the card the thread's turn is waiting at. `false` if it is
    /// not waiting at one.
    pub fn decide(&self, thread_id: i64, decision: Decision) -> bool {
        if let Decision::Answer(text) = decision {
            return self.inner.tools.questions().answer(thread_id, text);
        }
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
        let holding = self
            .inner
            .holding
            .load(std::sync::atomic::Ordering::Acquire);
        if self.active(t.id).is_none() && !holding {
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
            let agent = self.clone();
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                handle.spawn(async move {
                    let l = agent.lock_of(thread_id);
                    let _g = l.lock().await;
                    if let Ok(thread) = agent.thread(thread_id).await
                        && let Err(e) = agent.take_back_unread(&thread).await
                    {
                        eprintln!("could not write that a waiting message was stopped: {e}");
                    }
                });
            }
            return true;
        }
        match self.active(thread_id) {
            Some(a) => {
                a.stop.send_replace(true);
                true
            }
            None => {
                self.call_off(thread_id);
                false
            }
        }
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
