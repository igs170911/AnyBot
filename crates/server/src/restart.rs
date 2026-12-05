//! Restarting AnyBot from the page (to swap a restore in, FR-set-24): the
//! server ends the way a stop signal ends it, then the program starts itself
//! again in the same process (`anybot` does that part).

use std::sync::Arc;

use tokio::sync::watch;

/// Whether a restart was asked for. Cheap to clone; every clone is the same.
#[derive(Debug, Clone)]
pub struct Restart(Arc<watch::Sender<bool>>);

impl Default for Restart {
    fn default() -> Self {
        Self(Arc::new(watch::channel(false).0))
    }
}

impl Restart {
    /// Ask for a restart: the server stops taking requests and ends.
    pub(crate) fn request(&self) {
        self.0.send_replace(true);
    }

    /// Whether a restart was asked for.
    pub fn wanted(&self) -> bool {
        *self.0.borrow()
    }

    /// Resolves once a restart is asked for.
    pub fn requested(&self) -> impl Future<Output = ()> + Send + 'static {
        let mut rx = self.0.subscribe();
        async move {
            let _ = rx.wait_for(|v| *v).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_request_is_seen_by_every_clone() {
        let r = Restart::default();
        let other = r.clone();
        let waiting = tokio::spawn(other.requested());
        assert!(!r.wanted());
        r.request();
        waiting.await.unwrap();
        assert!(other.wanted());
        // asked before anyone waits: still seen
        r.requested().await;
    }
}
