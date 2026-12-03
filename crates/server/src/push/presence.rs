//! Which thread each device is looking at right now, as the pages report it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A report older than this no longer counts (pages repeat theirs every 10 seconds).
const FRESH: Duration = Duration::from_secs(25);

/// Devices whose page is visible and focused, with the thread it shows.
#[derive(Debug, Clone, Default)]
pub(crate) struct Presence {
    now: Arc<Mutex<HashMap<String, (Instant, i64)>>>,
    /// The last thread each device showed, even after the page was hidden.
    last: Arc<Mutex<HashMap<String, i64>>>,
}

impl Presence {
    /// A page reports: `thread` is the open thread when the page is visible and
    /// focused, or `None` when it is hidden or in the background. Returns the
    /// thread the device has just left for another one (FR-mem-26), if any.
    pub(crate) fn report(&self, device: &str, thread: Option<i64>) -> Option<i64> {
        let left = thread.and_then(|t| {
            let mut last = self
                .last
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            last.insert(device.to_owned(), t).filter(|old| *old != t)
        });
        let mut map = self
            .now
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match thread {
            Some(t) => {
                map.insert(device.to_owned(), (Instant::now(), t));
            }
            None => {
                map.remove(device);
            }
        }
        left
    }

    /// Whether `device` is looking at `thread` now.
    pub(crate) fn watching(&self, device: &str, thread: i64) -> bool {
        let map = self
            .now
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.get(device)
            .is_some_and(|(at, t)| *t == thread && at.elapsed() < FRESH)
    }
}
