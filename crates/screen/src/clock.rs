//! Where the time of one `computer` action goes (M6-polish.1): the phases it passes through, timed so that they add up
//! to the whole. Only measured and kept for the evaluation; nothing of it reaches the model.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// A stretch of an action. Time inside a phase that was entered from another counts for the inner one only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    /// Before the hand moves: which program is in front, the kept look, where the target is.
    Look,
    /// The permission gate.
    Gate,
    /// The input sent to the backend.
    Send,
    /// A quick picture of the screen.
    Glance,
    /// A deliberate sleep (the settle pace, time for typed text to arrive).
    Nap,
    /// The backend reading the screen with its elements.
    Read,
    /// Deciding whether the screen has stopped changing (what is left of waiting, apart from naps, glances and reads).
    Settle,
    /// Covering, numbering and comparing the look, and writing what changed.
    Outcome,
    /// Making the answer the model gets (the picture and its words).
    Reply,
    /// Waiting for the person at the desk to stop (M6-polish.4): their time, not the Bot's.
    Yield,
}

/// How many phases there are.
const PHASES: usize = 10;

const NAMES: [&str; PHASES] = [
    "look", "gate", "send", "glance", "nap", "read", "settle", "outcome", "reply", "yield",
];

/// How long each phase took in one action, and the whole of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Timing {
    pub total: Duration,
    phases: [Duration; PHASES],
    laps: [u32; PHASES],
}

impl Timing {
    /// How many times the screen was read with its elements (each is a driver walk of the windows).
    #[must_use]
    pub fn reads(&self) -> u32 {
        self.laps[Phase::Read as usize]
    }

    /// Every phase by name, then `other` (the part of the whole that no phase claimed: the sum of all of them is the total).
    #[must_use]
    pub fn parts(&self) -> Vec<(&'static str, Duration)> {
        let used: Duration = self.phases.iter().sum();
        let mut out: Vec<_> = NAMES.iter().copied().zip(self.phases).collect();
        out.push(("other", self.total.saturating_sub(used)));
        out
    }
}

struct State {
    stack: Vec<Phase>,
    since: Instant,
    began: Instant,
    phases: [Duration; PHASES],
    laps: [u32; PHASES],
}

impl State {
    fn charge(&mut self) {
        let now = Instant::now();
        if let Some(top) = self.stack.last() {
            self.phases[*top as usize] += now - self.since;
        }
        self.since = now;
    }
}

/// The stopwatch of the action in progress (one at a time: the tool runs one action at a time).
pub(crate) struct Clock {
    state: Mutex<State>,
    last: Mutex<Option<Timing>>,
}

impl Default for Clock {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            state: Mutex::new(State {
                stack: Vec::new(),
                since: now,
                began: now,
                phases: [Duration::ZERO; PHASES],
                laps: [0; PHASES],
            }),
            last: Mutex::new(None),
        }
    }
}

/// Ends its phase when dropped.
pub(crate) struct Lap(Arc<Clock>);

impl Drop for Lap {
    fn drop(&mut self) {
        let mut s = self.0.state.lock().unwrap_or_else(PoisonError::into_inner);
        s.charge();
        s.stack.pop();
    }
}

impl Clock {
    /// A new action begins: everything counted so far is dropped.
    pub(crate) fn begin(&self) {
        let now = Instant::now();
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        s.stack.clear();
        s.phases = [Duration::ZERO; PHASES];
        s.laps = [0; PHASES];
        s.since = now;
        s.began = now;
    }

    /// The action is over: its timing is kept for `last`.
    pub(crate) fn end(&self) {
        let timing = {
            let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            s.charge();
            Timing {
                total: s.began.elapsed(),
                phases: s.phases,
                laps: s.laps,
            }
        };
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) = Some(timing);
    }

    pub(crate) fn last(&self) -> Option<Timing> {
        self.last
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Enter `phase` until the returned lap is dropped.
    pub(crate) fn lap(self: &Arc<Self>, phase: Phase) -> Lap {
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        s.charge();
        s.stack.push(phase);
        s.laps[phase as usize] += 1;
        Lap(self.clone())
    }
}

#[cfg(test)]
mod tests;
