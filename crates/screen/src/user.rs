//! The person comes first (M6-polish.4): when someone moves the mouse or presses a key on the desktop the Bot works
//! on, the Bot steps aside, and goes on once the person has been still for a while. This is the clock of that, with no
//! desktop in it: a desktop that can tell its real input from the Bot's own feeds [`Activity::touch`], and the Bot
//! asks [`Activity::settle`] before it sends anything. Only the person's input is ever told to it; what the Bot sends
//! itself never is (INV-screen-6).

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long the person must have been still before the Bot sends input.
pub const QUIET: Duration = Duration::from_millis(1500);
/// The longest the Bot waits for that: a person still at the keyboard after this long is not waited for any more.
pub const MAX_WAIT: Duration = Duration::from_secs(60);

/// The last time a person used this desktop's mouse or keyboard.
#[derive(Debug)]
pub struct Activity {
    last: Mutex<Option<Instant>>,
    quiet: Duration,
    max: Duration,
}

/// What came of waiting for the person to be still.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settle {
    /// Nobody was at the desktop: no wait.
    Free,
    /// The person was there and stopped; the Bot waited this long, and what it knew of the screen may be old.
    Waited(Duration),
    /// The person did not stop within the longest wait.
    Busy,
}

impl Default for Activity {
    fn default() -> Self {
        Self::with(QUIET, MAX_WAIT)
    }
}

impl Activity {
    /// With the stillness and the longest wait of `QUIET` and `MAX_WAIT`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// With other times (the tests do not wait for seconds).
    #[must_use]
    pub fn with(quiet: Duration, max: Duration) -> Self {
        Self {
            last: Mutex::new(None),
            quiet,
            max,
        }
    }

    /// A person used the mouse or keyboard just now.
    pub fn touch(&self) {
        self.touch_at(Instant::now());
    }

    /// A person used the mouse or keyboard at `at` (an older time than one already known changes nothing).
    pub fn touch_at(&self, at: Instant) {
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        if last.is_none_or(|l| at > l) {
            *last = Some(at);
        }
    }

    /// How much longer until the person has been still for the quiet time, seen at `now`; nothing when they have.
    #[must_use]
    pub fn remaining(&self, now: Instant) -> Duration {
        let last = *self.last.lock().unwrap_or_else(|e| e.into_inner());
        last.map_or(Duration::ZERO, |l| {
            self.quiet.saturating_sub(now.saturating_duration_since(l))
        })
    }

    /// Whether a person used the desktop after `since`.
    #[must_use]
    pub fn touched_since(&self, since: Instant) -> bool {
        self.last
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some_and(|l| l > since)
    }

    /// Wait until the person has been still for the quiet time, at most the longest wait.
    pub async fn settle(&self) -> Settle {
        let began = Instant::now();
        let mut slept = false;
        loop {
            let now = Instant::now();
            let rest = self.remaining(now);
            let spent = now.saturating_duration_since(began);
            if rest.is_zero() {
                return if slept {
                    Settle::Waited(spent)
                } else {
                    Settle::Free
                };
            }
            if spent >= self.max {
                return Settle::Busy;
            }
            slept = true;
            tokio::time::sleep(rest.min(self.max - spent)).await;
        }
    }
}

/// Whether the input device named `name` is one that programs make events with (XTest on X11), which is the Bot's own
/// hand and never a person's.
#[cfg(any(target_os = "linux", test))]
#[must_use]
pub fn is_synthetic(name: &str) -> bool {
    name.to_ascii_lowercase().contains("xtest")
}

#[cfg(test)]
mod tests;
