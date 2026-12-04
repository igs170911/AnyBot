//! Watching the screen of a hand: the host tells the hand to send its picture while a page looks at it,
//! and passes the person's input on (FR-scr-14, FR-scr-15).

use std::sync::Arc;

use serde_json::Value;
use tokio::sync::broadcast::{self, error::RecvError};

use super::{Hub, Live, lock};
use crate::{Msg, words};

/// One page watching the screen of a hand. Dropping it is leaving; the last one to leave tells the hand to stop.
pub struct ScreenWatch {
    live: Arc<Live>,
    frames: broadcast::Receiver<String>,
}

impl ScreenWatch {
    /// The next picture, as the JSON text of a `frame` event; `None` when the hand's session ended.
    pub async fn next(&mut self) -> Option<String> {
        loop {
            match self.frames.recv().await {
                Ok(data) => return Some(data),
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return None,
            }
        }
    }
}

impl Drop for ScreenWatch {
    fn drop(&mut self) {
        let mut n = lock(&self.live.viewers);
        *n = n.saturating_sub(1);
        if *n == 0 {
            let _ = self.live.out.try_send(Msg::Watch { on: false });
        }
    }
}

impl Hub {
    /// Start watching the screen of the hand `id`; the hand sends its picture from now on.
    pub async fn watch(&self, id: i64) -> Result<ScreenWatch, String> {
        let live = self.alive(id).await?;
        let frames = live.frames.subscribe();
        *lock(&live.viewers) += 1;
        let watch = ScreenWatch {
            live: live.clone(),
            frames,
        };
        // every page that joins gets a picture at once, so the hand starts over
        if live.out.send(Msg::Watch { on: true }).await.is_err() {
            return Err(words::lost(&live.name));
        }
        Ok(watch)
    }

    /// Whether `watch` is still on the session of the hand `id` (it is not after the hand came back).
    pub fn watching_current(&self, id: i64, watch: &ScreenWatch) -> bool {
        lock(&self.inner.live)
            .get(&id)
            .is_some_and(|l| Arc::ptr_eq(l, &watch.live))
    }

    /// How many pages watch the screen of the hand `id`.
    pub fn viewers(&self, id: i64) -> usize {
        lock(&self.inner.live)
            .get(&id)
            .map_or(0, |l| *lock(&l.viewers))
    }

    /// Give the hand `id` what the person did in the live view of its screen.
    pub async fn screen_input(&self, id: i64, input: Value) -> Result<(), String> {
        let live = self.alive(id).await?;
        live.out
            .send(Msg::Input { input })
            .await
            .map_err(|_| words::lost(&live.name))
    }
}
