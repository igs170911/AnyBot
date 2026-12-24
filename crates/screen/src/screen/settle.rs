//! Waiting for the picture to stop changing after an action, and reading the elements once it has.

use std::time::Instant;

use super::{SEEN_FOR, SETTLE_MAX, Screen, lock, region, still};
use crate::backend::Shot;
use crate::frame::Frame;

/// How many rests of the pace a click or an opened program gets to show anything before it is told to have done nothing.
const LATE: u32 = 15;
/// How many a batch's step gets to bring what it should.
const ANSWER: u32 = 50;

impl Screen {
    /// How long what a step should bring is waited for: with the pace of the screen, 4 seconds (tests use none).
    pub(crate) fn answer_wait(&self) -> std::time::Duration {
        self.settle * ANSWER
    }

    /// The look after an action that should show something and showed nothing yet: a page that asks its server, a
    /// program that starts, answer after the picture was first still. Watched a little longer, and looked at again once
    /// it stirs; else it is `shot`, the look there is.
    pub(super) async fn late(&self, shot: Shot, before: Option<&Frame>) -> Result<Shot, String> {
        if !before.is_some_and(|b| b.nearly(&shot.frame)) {
            return Ok(shot);
        }
        for _ in 0..LATE {
            if self.settle.is_zero() {
                break;
            }
            self.nap(self.settle).await;
            let now = self.glance().await?;
            if !now.nearly(&shot.frame) {
                return self.settled().await;
            }
        }
        Ok(shot)
    }

    /// Wait briefly after an action for the UI to start painting; returns `(frame, already_stable)`.
    async fn first_glance(&self, within: Option<crate::backend::Rect>) -> (Option<Frame>, bool) {
        let before_act = lock(&self.shared.seen_last).clone();
        self.nap(self.settle).await;
        let mut prev = self.glance().await.ok();
        let mut stable = false;
        if !self.settle.is_zero() {
            for _ in 0..2 {
                let same_as_before =
                    matches!((&before_act, &prev), (Some(a), Some(b)) if a.nearly_in(b, within));
                if !same_as_before {
                    break;
                }
                self.nap(self.settle).await;
                let cur = self.glance().await.ok();
                stable = matches!((&prev, &cur), (Some(a), Some(b)) if a.nearly_in(b, within));
                prev = cur;
            }
        }
        (prev, stable)
    }

    /// The look after an action, once the picture has stopped changing, for at most a second (FR-scr-5). The quick
    /// pictures, which cost almost nothing, are compared until two in a row are (nearly) the same in the window looked at
    /// last; then the elements are read once, and a quick picture afterwards that is (nearly) the one the read began with
    /// in the window of the elements says nothing moved meanwhile and they are true; else, or when the read found no
    /// elements yet (a dialog comes up before it can be read), they are read again (#538: no long pause first, and
    /// nothing a read missed is believed).
    pub(crate) async fn settled(&self) -> Result<Shot, String> {
        let end = Instant::now() + SETTLE_MAX;
        let mut within = lock(&self.shared.looked)
            .as_ref()
            .and_then(|l| region(&l.shot));
        let (mut prev, mut stable) = self.first_glance(within).await;
        // a window with no elements at all (a terminal) stays so: only one more reading is given to it
        let mut empty_again = true;
        let mut first = true;
        loop {
            while !stable && Instant::now() < end {
                self.nap(self.settle).await;
                let cur = self.glance().await.ok();
                let same = matches!((&prev, &cur), (Some(a), Some(b)) if a.nearly_in(b, within));
                prev = cur;
                if same || prev.is_none() {
                    break;
                }
            }
            if std::mem::take(&mut first)
                && let Some(shot) = self.kept_for(prev.as_ref()).await
            {
                return Ok(shot);
            }
            stable = false;
            let shot = self.read(prev.take()).await?;
            prev = self.glance().await.ok();
            let waits = shot.elements.is_empty() && std::mem::take(&mut empty_again);
            let done = !waits && prev.as_ref().is_none_or(|f| still(&shot, f));
            if done || Instant::now() >= end {
                return Ok(shot);
            }
            within = region(&shot);
        }
    }

    /// The last full look, when the picture now is (nearly) the one it was made of in the same program and window: what
    /// the action did moved nothing, so the elements of that look are still true and are not read again.
    async fn kept_for(&self, now: Option<&Frame>) -> Option<Shot> {
        let now = now?;
        let shot = {
            let looked = lock(&self.shared.looked);
            let l = looked.as_ref()?;
            (!l.shot.elements.is_empty() && l.at.elapsed() < SEEN_FOR && still(&l.shot, now))
                .then(|| l.shot.clone())?
        };
        let front = self.backend.front().await.ok()?;
        (front == shot.front).then_some(shot)
    }
}
