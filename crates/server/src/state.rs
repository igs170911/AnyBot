//! Shared state of the HTTP handlers.

use anybot_store::Db;
use tokio::sync::watch;

/// Cheap to clone; every handler gets one.
#[derive(Debug, Clone)]
pub struct AppState {
    db: Db,
    shutdown: watch::Sender<bool>,
}

impl AppState {
    /// State on top of an opened database.
    pub fn new(db: Db) -> Self {
        Self {
            db,
            shutdown: watch::channel(false).0,
        }
    }

    /// The database.
    pub fn db(&self) -> &Db {
        &self.db
    }

    /// Tell long-lived responses (SSE) to finish.
    pub(crate) fn begin_shutdown(&self) {
        let _ = self.shutdown.send(true);
    }
}
