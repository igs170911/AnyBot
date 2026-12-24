//! This run of AnyBot: when it started, where it really listens, and whether
//! it should start again once it has stopped (FR-set-18, 28).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tokio::sync::watch;

#[derive(Debug)]
struct Inner {
    started: Instant,
    listen: Mutex<Option<(String, u16)>>,
    restart: watch::Sender<bool>,
    exe: Mutex<Option<PathBuf>>,
    updating: tokio::sync::Mutex<()>,
    chores: crate::chores::Chores,
}

/// Cheap to clone; one per process run.
#[derive(Debug, Clone)]
pub struct Run(Arc<Inner>);

impl Default for Run {
    fn default() -> Self {
        Self(Arc::new(Inner {
            started: Instant::now(),
            listen: Mutex::new(None),
            restart: watch::channel(false).0,
            exe: Mutex::new(None),
            updating: tokio::sync::Mutex::new(()),
            chores: crate::chores::Chores::default(),
        }))
    }
}

impl Run {
    /// Whole seconds since this run started.
    pub fn uptime_secs(&self) -> u64 {
        self.0.started.elapsed().as_secs()
    }

    /// Remember the address and port the server got (the port may be a later
    /// one when the wanted one was taken).
    pub fn set_listening(&self, bind: &str, port: u16) {
        if let Ok(mut l) = self.0.listen.lock() {
            *l = Some((bind.to_owned(), port));
        }
    }

    /// The address and port the server got, once known.
    pub fn listening(&self) -> Option<(String, u16)> {
        self.0.listen.lock().ok().and_then(|l| l.clone())
    }

    /// Remember the path of the running program, taken when it started (after
    /// an update replaced the file, the system no longer gives the right one).
    pub fn set_exe(&self, exe: PathBuf) {
        if let Ok(mut e) = self.0.exe.lock() {
            *e = Some(exe);
        }
    }

    /// The path of the running program, once told.
    pub fn exe(&self) -> Option<PathBuf> {
        self.0.exe.lock().ok().and_then(|e| e.clone())
    }

    /// Held while an update is being put in place: one at a time.
    pub fn try_updating(&self) -> Option<tokio::sync::MutexGuard<'_, ()>> {
        self.0.updating.try_lock().ok()
    }

    /// The long chores the person starts from the pages.
    pub(crate) fn chores(&self) -> &crate::chores::Chores {
        &self.0.chores
    }

    /// Ask for a restart: the server stops as usual and the program starts again.
    pub fn request_restart(&self) {
        self.0.restart.send_replace(true);
    }

    /// Whether a restart was asked for.
    pub fn restart_wanted(&self) -> bool {
        *self.0.restart.borrow()
    }

    /// Resolves once a restart is asked for.
    pub fn restart_requested(&self) -> impl Future<Output = ()> + Send + 'static {
        let mut rx = self.0.restart.subscribe();
        async move {
            let _ = rx.wait_for(|v| *v).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_restart_request_wakes_the_waiter_and_is_remembered() {
        let run = Run::default();
        assert!(!run.restart_wanted());
        let waiting = tokio::spawn(run.restart_requested());
        run.request_restart();
        waiting.await.unwrap();
        assert!(run.restart_wanted());
        // asked before waiting starts: still resolves at once
        run.restart_requested().await;
    }

    #[test]
    fn the_listening_address_is_unknown_until_set() {
        let run = Run::default();
        assert_eq!(run.listening(), None);
        run.set_listening("0.0.0.0", 7701);
        assert_eq!(run.listening(), Some(("0.0.0.0".into(), 7701)));
        assert!(run.uptime_secs() < 5);
    }
}
