//! How many threads of one Bot run at once; the rest wait their turn.

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;

use anybot_store::Thread;
use serde::Serialize;

use crate::agent::{Active, Agent, lock};
use crate::runner;

#[cfg(test)]
mod tests;

/// What a thread is doing now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ThreadState {
    /// Nothing is running.
    Idle,
    /// A turn is running.
    Running,
    /// A message is waiting for a free slot of its Bot.
    Queued,
    /// A card (approval, question, step limit, stuck) waits for the person.
    Waiting,
}

/// The running and waiting threads of one Bot.
#[derive(Default)]
pub(crate) struct BotSlots {
    limit: usize,
    running: HashSet<i64>,
    waiting: VecDeque<(Thread, Arc<Active>)>,
}

impl Agent {
    /// Start the thread's runner, or put it in line behind the Bot's other
    /// threads. The caller holds the thread's lock.
    pub(crate) fn start(&self, thread: &Thread) {
        self.start_with(thread, None);
    }

    /// Like [`Agent::start`]; the first turn replaces the answer of turn `regen`.
    pub(crate) fn start_with(&self, thread: &Thread, regen: Option<i64>) {
        self.watch_jobs();
        // nothing starts that cannot be recorded (the caller's own write came first)
        if self.ensure_writable().is_err() {
            return;
        }
        let limit = self.tuning().max_threads;
        let active = self.activate(thread.id, regen);
        let go = {
            let mut slots = lock(&self.inner.slots);
            let s = slots.entry(thread.bot_id).or_default();
            s.limit = limit;
            if s.running.len() < limit {
                s.running.insert(thread.id);
                true
            } else {
                s.waiting.push_back((thread.clone(), active.clone()));
                false
            }
        };
        if go {
            tokio::spawn(runner::run_thread(self.clone(), thread.clone(), active));
        }
    }

    /// Start the runner of a helper: it takes none of the Bot's slots, since the conversation that waits for it
    /// holds one (a helper in line behind that one would never start).
    pub(crate) fn start_helper(&self, thread: &Thread) {
        if self.ensure_writable().is_ok() {
            let active = self.activate(thread.id, None);
            tokio::spawn(runner::run_thread(self.clone(), thread.clone(), active));
        }
    }

    /// A runner ended: give its slot to the next thread in line.
    pub(crate) fn release(&self, thread_id: i64) {
        let next: Vec<(Thread, Arc<Active>)> = {
            let mut slots = lock(&self.inner.slots);
            let mut next = Vec::new();
            for s in slots.values_mut() {
                if !s.running.remove(&thread_id) {
                    continue;
                }
                while s.running.len() < s.limit {
                    let Some((t, a)) = s.waiting.pop_front() else {
                        break;
                    };
                    s.running.insert(t.id);
                    next.push((t, a));
                }
                break;
            }
            next
        };
        for (t, a) in next {
            tokio::spawn(runner::run_thread(self.clone(), t, a));
        }
    }

    /// Take a thread out of the line. `false` if it was not waiting.
    pub(crate) fn unqueue(&self, thread_id: i64) -> bool {
        let found = {
            let mut slots = lock(&self.inner.slots);
            slots.values_mut().find_map(|s| {
                let at = s.waiting.iter().position(|(t, _)| t.id == thread_id)?;
                s.waiting.remove(at)
            })
        };
        match found {
            Some((_, a)) => {
                self.deactivate(thread_id, &a);
                true
            }
            None => false,
        }
    }

    /// Whether the thread is waiting for a free slot.
    pub fn is_waiting(&self, thread_id: i64) -> bool {
        lock(&self.inner.slots)
            .values()
            .any(|s| s.waiting.iter().any(|(t, _)| t.id == thread_id))
    }

    /// What the thread is doing now.
    pub fn state_of(&self, thread_id: i64) -> ThreadState {
        if self.is_waiting(thread_id) {
            ThreadState::Queued
        } else if self.active(thread_id).is_some() {
            ThreadState::Running
        } else {
            ThreadState::Idle
        }
    }
}
