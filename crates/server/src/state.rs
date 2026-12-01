//! Shared state of the HTTP handlers.

use std::sync::{Arc, Mutex};

use std::future::Future;

use anybot_store::Db;
use tokio::sync::watch;

use crate::lockout::Lockout;

/// Cheap to clone; every handler gets one.
#[derive(Debug, Clone)]
pub struct AppState {
    pub(crate) db: Db,
    lockout: Arc<Mutex<Lockout>>,
    shutdown: watch::Sender<bool>,
}

impl AppState {
    /// State on top of an opened database.
    pub fn new(db: Db) -> Self {
        Self {
            db,
            lockout: Arc::new(Mutex::new(Lockout::default())),
            shutdown: watch::channel(false).0,
        }
    }

    /// The database.
    pub fn db(&self) -> &Db {
        &self.db
    }

    /// The login lockout counter.
    pub(crate) fn lockout(&self) -> std::sync::MutexGuard<'_, Lockout> {
        self.lockout
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Tell long-lived responses (SSE) to finish.
    pub(crate) fn begin_shutdown(&self) {
        let _ = self.shutdown.send(true);
    }

    /// Resolves when shutdown begins.
    pub(crate) fn shutting_down(&self) -> impl Future<Output = ()> + Send + 'static {
        let mut rx = self.shutdown.subscribe();
        async move {
            // The sender lives as long as any state clone, so Err cannot happen.
            let _ = rx.wait_for(|v| *v).await;
        }
    }
}
