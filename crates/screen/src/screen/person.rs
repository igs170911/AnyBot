//! Giving way to the person at the desk (M6-polish.4): before an action sends input, the Bot waits until they have been
//! still; what it knew of the screen is then taken for old, so the action looks again (INV-screen-6, INV-screen-7).

use std::time::Instant;

use super::{Screen, lock};
use crate::clock::Phase;
use crate::user::Settle;
use crate::words;

impl Screen {
    /// Wait until the person has been still, when this desktop is one that is watched. `Ok(Some(words))` when it had
    /// to wait: the last look is dropped, so the target is found again by the path of a screen that changed (a number
    /// that is no longer the same element is refused with the fresh list), and the words go with the answer. `Err`
    /// when the person did not stop within the longest wait: nothing is sent.
    pub(crate) async fn make_way(&self) -> Result<Option<&'static str>, String> {
        let Some(person) = self.backend.user_activity() else {
            return Ok(None);
        };
        let settled = {
            let _lap = self.lap(Phase::Yield);
            person.settle().await
        };
        match settled {
            Settle::Free => Ok(None),
            Settle::Waited(_) => {
                *lock(&self.shared.looked) = None;
                Ok(Some(words::AFTER_PERSON))
            }
            Settle::Busy => Err(words::USER_BUSY.to_owned()),
        }
    }

    /// Whether the person used the mouse or keyboard after `since` (never, where they are not watched).
    pub(crate) fn person_since(&self, since: Instant) -> bool {
        self.backend
            .user_activity()
            .is_some_and(|a| a.touched_since(since))
    }
}
