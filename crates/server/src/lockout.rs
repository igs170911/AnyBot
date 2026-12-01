//! Login failure counter: too many wrong passwords lock logins for a while.

use std::time::{Duration, Instant};

/// Failures allowed before the first lock.
const FREE_FAILURES: u32 = 5;
/// Length of the first lock; each further failure doubles it.
const BASE_LOCK: Duration = Duration::from_secs(60);
/// Longest lock.
const MAX_LOCK: Duration = Duration::from_secs(24 * 3600);

/// In-memory state; a restart clears it.
#[derive(Debug, Default)]
pub struct Lockout {
    failures: u32,
    locked_until: Option<Instant>,
}

impl Lockout {
    /// Seconds still locked, or `None` if a login attempt may be checked.
    pub fn remaining(&self, now: Instant) -> Option<u64> {
        let until = self.locked_until?;
        let left = until.checked_duration_since(now)?;
        Some(left.as_secs() + u64::from(left.subsec_nanos() > 0))
    }

    /// Record a wrong password.
    pub fn failed(&mut self, now: Instant) {
        self.failures = self.failures.saturating_add(1);
        if self.failures >= FREE_FAILURES {
            let doublings = (self.failures - FREE_FAILURES).min(20);
            let lock = BASE_LOCK.saturating_mul(1 << doublings).min(MAX_LOCK);
            self.locked_until = Some(now + lock);
        }
    }

    /// Record a correct password.
    pub fn succeeded(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_doubles_after_five() {
        let t0 = Instant::now();
        let mut l = Lockout::default();
        for _ in 0..4 {
            l.failed(t0);
        }
        assert_eq!(l.remaining(t0), None);
        l.failed(t0);
        assert_eq!(l.remaining(t0), Some(60));
        l.failed(t0);
        assert_eq!(l.remaining(t0), Some(120));
        l.failed(t0);
        assert_eq!(l.remaining(t0), Some(240));
        assert_eq!(l.remaining(t0 + Duration::from_secs(241)), None);
        l.succeeded();
        assert_eq!(l.remaining(t0), None);
    }
}
