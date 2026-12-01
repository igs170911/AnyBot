//! Shared state of the HTTP handlers.

use std::sync::{Arc, Mutex};

use std::future::Future;

use anybot_provider::Backoff;
use anybot_store::Db;
use tokio::sync::{broadcast, watch};

use crate::lockout::Lockouts;

/// Cheap to clone; every handler gets one.
#[derive(Debug, Clone)]
pub struct AppState {
    pub(crate) db: Db,
    lockout: Arc<Mutex<Lockouts>>,
    shutdown: watch::Sender<bool>,
    revoked: broadcast::Sender<String>,
    backoff: Backoff,
}

impl AppState {
    /// State on top of an opened database.
    pub fn new(db: Db) -> Self {
        Self {
            db,
            lockout: Arc::new(Mutex::new(Lockouts::default())),
            shutdown: watch::channel(false).0,
            revoked: broadcast::channel(64).0,
            backoff: Backoff::default(),
        }
    }

    /// Use other waits between retries of model calls (tests use none).
    #[must_use]
    pub fn with_backoff(mut self, backoff: Backoff) -> Self {
        self.backoff = backoff;
        self
    }

    /// Waiting rules for retrying model calls.
    pub(crate) fn backoff(&self) -> Backoff {
        self.backoff
    }

    /// The database.
    pub fn db(&self) -> &Db {
        &self.db
    }

    /// The login lockout counter.
    pub(crate) fn lockout(&self) -> std::sync::MutexGuard<'_, Lockouts> {
        self.lockout
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Revoke a device; its open streams are told to close.
    pub(crate) async fn revoke_device(&self, id: &str) -> Result<bool, anybot_store::Error> {
        let found = self.db.revoke_device(id).await?;
        let _ = self.revoked.send(id.to_owned());
        Ok(found)
    }

    /// Ids of devices revoked from now on.
    pub(crate) fn revocations(&self) -> broadcast::Receiver<String> {
        self.revoked.subscribe()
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
