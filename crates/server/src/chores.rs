//! The long chores the person starts from the pages (back up now, check the database): the
//! request is answered at once, the work goes on behind it, and the pages ask how it goes.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use anybot_store::Db;

/// How the last database check of this run went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Checked {
    /// The problems found; none when the database is sound.
    Found(Vec<String>),
    /// It could not be checked.
    Failed,
}

/// One chore at a time of each kind.
#[derive(Debug, Default)]
struct Turn(AtomicBool);

/// Gives the turn back when the work ends, however it ends.
struct Held(Arc<Turn>);

impl Drop for Held {
    fn drop(&mut self) {
        self.0.0.store(false, Ordering::SeqCst);
    }
}

impl Turn {
    fn take(self: &Arc<Self>) -> Option<Held> {
        (!self.0.swap(true, Ordering::SeqCst)).then(|| Held(self.clone()))
    }

    fn taken(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Cheap to clone; one per process run.
#[derive(Debug, Clone, Default)]
pub(crate) struct Chores {
    backup: Arc<Turn>,
    check: Arc<Turn>,
    checked: Arc<Mutex<Option<Checked>>>,
}

impl Chores {
    /// Back up now, unless that is already going on. How it went is an event (`backup.done`,
    /// `backup.failed`), as for the daily one.
    pub(crate) fn back_up(&self, db: &Db) {
        let Some(turn) = self.backup.take() else {
            return;
        };
        let db = db.clone();
        tokio::spawn(async move {
            let _turn = turn;
            // a failure is written down and logged where it happens
            let _ = crate::backup::back_up(&db, false).await;
        });
    }

    /// Whether a backup the person asked for is being made.
    pub(crate) fn backing_up(&self) -> bool {
        self.backup.taken()
    }

    /// Check the database, unless that is already going on.
    pub(crate) fn check(&self, db: &Db) {
        let Some(turn) = self.check.take() else {
            return;
        };
        let (db, checked) = (db.clone(), self.checked.clone());
        *checked.lock().unwrap_or_else(PoisonError::into_inner) = None;
        tokio::spawn(async move {
            let _turn = turn;
            let out = db
                .integrity_check()
                .await
                .map_or(Checked::Failed, Checked::Found);
            *checked.lock().unwrap_or_else(PoisonError::into_inner) = Some(out);
        });
    }

    /// Whether the database is being checked, and how the last check went.
    pub(crate) fn check_state(&self) -> (bool, Option<Checked>) {
        // the turn first: a check that ended has its answer in place before it gives the turn back
        let running = self.check.taken();
        let last = self
            .checked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        (running, last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_is_held_by_one_and_given_back_when_the_work_ends() {
        let turn = Arc::new(Turn::default());
        let held = turn.take();
        assert!(held.is_some() && turn.taken());
        assert!(turn.take().is_none(), "one at a time");
        assert!(turn.taken(), "a refused one does not give it back");
        drop(held);
        assert!(!turn.taken());
        assert!(turn.take().is_some());
    }
}
