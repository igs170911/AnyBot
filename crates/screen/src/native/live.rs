//! Looking at this computer's screen for the live view: the quick look where the desktop has one, else the driver.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{Native, lock};
use crate::backend::{Error, Result};
use crate::frame::Frame;
use crate::shoot::{Raw, Shoot};

impl Native {
    /// What `take` gets from the quick look; `None` when there is none, or it failed in a way the driver can cover for.
    async fn quickly<T: Send + 'static>(
        &self,
        take: impl FnOnce(&dyn Shoot) -> Result<T> + Send + 'static,
    ) -> Result<Option<T>> {
        let known = *lock(&self.screen);
        let shooter: Option<Arc<dyn Shoot>> = self.shooter.clone();
        let Some(shooter) = shooter.filter(|_| known.0 > 0 && known.1 > 0) else {
            return Ok(None);
        };
        match tokio::task::spawn_blocking(move || take(shooter.as_ref())).await {
            Ok(Ok(got)) => Ok(Some(got)),
            // the driver cannot see a desktop that ended, or a screen that is off, either
            Ok(Err(e @ (Error::Gone(_) | Error::NotReady(_)))) => Err(e),
            Ok(Err(Error::Failed(_))) | Err(_) => Ok(None),
        }
    }

    /// The quick look saw a screen of this size. When the resolution changed, the driver says how big the screen is
    /// now, for where presses land.
    async fn saw(&self, now: (u32, u32)) -> Result<()> {
        let before = lock(&self.looked).replace(now);
        if before.is_some_and(|was| was != now) {
            self.desktop().await?;
        }
        Ok(())
    }

    /// The screen for the live view: the quick look when there is one, in the size the driver reports the screen in
    /// (a scaled desktop copies more pixels than it has points), else the driver's screenshot.
    pub(super) async fn live_frame(&self) -> Result<Frame> {
        let Some(frame) = self.quickly(|s| s.shoot()).await? else {
            return self.desktop().await;
        };
        self.saw((frame.w, frame.h)).await?;
        let known = *lock(&self.screen);
        let size = (
            u32::try_from(known.0).unwrap_or(1),
            u32::try_from(known.1).unwrap_or(1),
        );
        Ok(if (frame.w, frame.h) == size {
            frame
        } else {
            frame.resized(size.0, size.1)
        })
    }

    /// The driver covers for the quick look, no more often than the desktop can bear ([`Shoot::apart`]): whether it may
    /// look now, waiting for its turn when that comes within `wait` (always, for one who needs the screen of now).
    async fn driver_may_look(&self, wait: Duration) -> bool {
        let apart = self.shooter.as_ref().map_or(Duration::ZERO, |s| s.apart());
        let last = *lock(&self.covered);
        let left = last.map_or(Duration::ZERO, |at| apart.saturating_sub(at.elapsed()));
        if !wait.is_zero() && left > wait {
            tokio::time::sleep(wait).await;
            return false;
        }
        tokio::time::sleep(left).await;
        *lock(&self.covered) = Some(Instant::now());
        true
    }

    /// The same for the live video, as it was copied.
    pub(super) async fn live_look(&self, wait: Duration) -> Result<Option<Raw>> {
        let Some(got) = self.quickly(move |s| s.look(wait)).await? else {
            if !self.driver_may_look(wait).await {
                return Ok(None);
            }
            return self.desktop().await.map(|f| Some(f.into()));
        };
        if let Some(raw) = &got {
            self.saw((raw.w, raw.h)).await?;
        }
        Ok(got)
    }
}
