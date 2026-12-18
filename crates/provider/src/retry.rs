//! How long to wait before trying a temporary failure again.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Retries after the first attempt.
pub const MAX_RETRIES: u32 = anybot_core::limits::PROVIDER_MAX_RETRIES;

/// Waiting rules between attempts: base, 2x base, 4x base, each spread by
/// 20 percent; a server's `Retry-After` wins, up to a cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backoff {
    /// Wait before the first retry.
    pub base: Duration,
    /// Longest `Retry-After` that is honoured.
    pub retry_after_cap: Duration,
    /// Spread each wait by up to 20 percent either way.
    pub jitter: bool,
}

impl Default for Backoff {
    fn default() -> Self {
        Self {
            base: Duration::from_secs(1),
            retry_after_cap: Duration::from_secs(30),
            jitter: true,
        }
    }
}

impl Backoff {
    /// No waiting at all, for tests.
    pub fn instant() -> Self {
        Self {
            base: Duration::ZERO,
            retry_after_cap: Duration::ZERO,
            jitter: false,
        }
    }

    /// Wait before retry number `retry` (0 for the first retry).
    pub fn delay(&self, retry: u32, retry_after: Option<Duration>) -> Duration {
        if let Some(d) = retry_after {
            return d.min(self.retry_after_cap);
        }
        let wait = self.base * 2u32.saturating_pow(retry);
        if self.jitter {
            wait.mul_f64(0.8 + 0.4 * unit_noise())
        } else {
            wait
        }
    }
}

/// A number in `0..1` that differs from call to call.
fn unit_noise() -> f64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    f64::from(nanos % 1000) / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-prov-20
    #[test]
    fn backoff_doubles_and_honours_retry_after() {
        let b = Backoff {
            jitter: false,
            ..Backoff::default()
        };
        assert_eq!(b.delay(0, None), Duration::from_secs(1));
        assert_eq!(b.delay(2, None), Duration::from_secs(4));
        assert_eq!(
            b.delay(0, Some(Duration::from_secs(9))),
            Duration::from_secs(9)
        );
        assert_eq!(
            b.delay(0, Some(Duration::from_secs(300))),
            Duration::from_secs(30)
        );
        let j = Backoff::default().delay(1, None);
        assert!(j >= Duration::from_millis(1600) && j <= Duration::from_millis(2400));
    }
}
