//! Which calls an external agent wrote in one message (INV-turn-11): they come one after the other, and what the first
//! of them gave was not read yet when the last was written. AnyBot's own model hands in a message whole, and is told
//! after it.

use std::time::{Duration, Instant};

/// A call that comes sooner after the answer to the one before it was written together with it: no model reads an answer
/// and writes a call in that time. Of 7,321 calls (12-26 to 12-31) those of one message came within 0.4 seconds and the
/// others after 0.7.
const TOGETHER: Duration = Duration::from_millis(500);

/// The message whose calls are coming in.
#[derive(Debug, Default)]
pub(super) struct Message {
    /// When the last call was answered.
    answered: Option<Instant>,
    /// The call now was written together with the one before it.
    together: bool,
    /// A call of this message failed already.
    failed: bool,
    /// The model was told to change its way in the answer to a call of this message.
    told: bool,
}

impl Message {
    /// A call comes at `now`.
    pub(super) fn comes(&mut self, now: Instant) {
        self.together = self
            .answered
            .is_some_and(|at| now.saturating_duration_since(at) < TOGETHER);
        if !self.together {
            self.failed = false;
            self.told = false;
        }
    }

    /// The call was answered at `now`.
    pub(super) fn answered(&mut self, now: Instant) {
        self.answered = Some(now);
    }

    /// The call failed: whether that is one more failure. One mistake takes the calls written after it along.
    pub(super) fn fails(&mut self) -> bool {
        !(std::mem::replace(&mut self.failed, true) && self.together)
    }

    /// The model is told to change its way, with the answer to this call.
    pub(super) fn tells(&mut self) {
        self.told = true;
    }

    /// Whether the model could have read what it was told when it wrote this call.
    pub(super) fn has_read(&self) -> bool {
        !(self.told && self.together)
    }
}
