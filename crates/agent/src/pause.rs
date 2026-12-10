//! A full disk (wiki 11, 「磁碟滿了」): no Bot works without a record of it,
//! so while the store cannot write, running turns are stopped, and a message
//! or a new turn is refused with the coded error `disk_full`.

use crate::agent::Agent;
use crate::error::{Error, Result};

impl Agent {
    /// `Err` (the coded `disk_full`) while the disk is full: nothing may start.
    pub(crate) fn ensure_writable(&self) -> Result<()> {
        if self.db().disk_full() {
            return Err(Error::Store(anybot_store::Error::DiskFull));
        }
        Ok(())
    }

    /// Ask every running turn to stop and take the waiting ones out of line.
    /// Returns how many threads were asked.
    pub fn stop_all(&self) -> usize {
        let ids = self.active_ids();
        ids.into_iter().filter(|id| self.stop(*id)).count()
    }

    /// Whenever the disk turns full, stop everything that runs. The Bots stay
    /// idle afterwards: only the normal rules start a turn again.
    pub async fn pause_while_disk_full(self) {
        let mut full = self.db().watch_disk_full();
        while full.changed().await.is_ok() {
            if *full.borrow_and_update() {
                self.stop_all();
            }
        }
    }
}

#[cfg(test)]
#[path = "pause_tests.rs"]
mod tests;
