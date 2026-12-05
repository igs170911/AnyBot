//! The clock the timer reads and sleeps on: the real one, or one a test
//! moves by hand.

use std::time::Duration;

use crate::hands::BoxFuture;
use crate::schedule::Zone;

/// Longest single sleep of the real clock, so a computer waking from sleep
/// (or a clock set by hand) is noticed soon.
const NAP: i64 = 30_000;

/// What the timer needs from the time.
pub trait Clock: Send + Sync {
    /// Now, ms since the epoch.
    fn now_ms(&self) -> i64;
    /// Wake at `ms` or a little before (the timer looks again then).
    fn sleep_until(&self, ms: i64) -> BoxFuture<'_, ()>;
    /// The time zone clock times are read in.
    fn zone(&self) -> Zone;
}

/// The computer's own clock and time zone.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
    }

    fn sleep_until(&self, ms: i64) -> BoxFuture<'_, ()> {
        let wait = (ms - self.now_ms()).clamp(0, NAP);
        Box::pin(tokio::time::sleep(Duration::from_millis(
            u64::try_from(wait).unwrap_or(0),
        )))
    }

    fn zone(&self) -> Zone {
        Zone::Here
    }
}

#[cfg(test)]
pub(crate) mod fake {
    //! A clock a test moves by hand.

    use tokio::sync::watch;

    use super::{BoxFuture, Clock, Zone};

    /// Taipei's offset: no summer time.
    pub const TAIPEI: i32 = 8 * 3600;

    pub struct FakeClock {
        now: watch::Sender<i64>,
    }

    impl FakeClock {
        pub fn at(ms: i64) -> Self {
            Self {
                now: watch::channel(ms).0,
            }
        }

        pub fn set(&self, ms: i64) {
            self.now.send_replace(ms);
        }
    }

    impl Clock for FakeClock {
        fn now_ms(&self) -> i64 {
            *self.now.borrow()
        }

        fn sleep_until(&self, ms: i64) -> BoxFuture<'_, ()> {
            let mut rx = self.now.subscribe();
            Box::pin(async move {
                let _ = rx.wait_for(|t| *t >= ms).await;
            })
        }

        fn zone(&self) -> Zone {
            Zone::Fixed(TAIPEI)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_real_clock_naps_at_most_half_a_minute() {
        let c = SystemClock;
        assert!(c.now_ms() > 1_700_000_000_000);
        assert_eq!(c.zone(), Zone::Here);
        let t = std::time::Instant::now();
        c.sleep_until(c.now_ms() - 1000).await;
        assert!(t.elapsed() < Duration::from_millis(500));
    }
}
