//! Models that just failed are skipped for a while.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// In-memory list of (service, model) pairs resting after a failure.
#[derive(Debug)]
pub struct Cooldown {
    until: Mutex<HashMap<(i64, String), Instant>>,
    span: Duration,
}

impl Cooldown {
    /// A list whose entries rest for `span`.
    pub fn new(span: Duration) -> Self {
        Self {
            until: Mutex::new(HashMap::new()),
            span,
        }
    }

    /// Start resting this model.
    pub fn put(&self, provider_id: i64, model: &str) {
        if let Ok(mut m) = self.until.lock() {
            m.insert((provider_id, model.to_owned()), Instant::now() + self.span);
        }
    }

    /// Whether this model is still resting.
    pub fn is_cooling(&self, provider_id: i64, model: &str) -> bool {
        let Ok(mut m) = self.until.lock() else {
            return false;
        };
        let key = (provider_id, model.to_owned());
        match m.get(&key) {
            Some(t) if *t > Instant::now() => true,
            Some(_) => {
                m.remove(&key);
                false
            }
            None => false,
        }
    }
}
