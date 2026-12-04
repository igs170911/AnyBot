//! The hand's side of the live view of its screen: while the host says someone watches, the picture goes
//! over about three times a second, and only when it changed (FR-scr-14, NFR-scr-2).

use std::sync::Arc;
use std::time::Duration;

use anybot_tools::BoxFuture;
use serde_json::Value;
use tokio::sync::mpsc;

use crate::Msg;
use crate::proto::{LIVE_SCREEN, LIVE_STREAM};

/// How often the screen is looked at while somebody watches.
pub const LIVE_EVERY: Duration = Duration::from_millis(300);

/// What the hand shows of its screen and lets the person do on it; the screen crate is behind it.
pub trait LiveScreen: Send + Sync {
    /// The picture now: a number that is the same for the same pixels, and the JSON text the page
    /// gets as a `frame` event. `None` when the screen cannot be looked at now.
    fn look(&self) -> BoxFuture<'_, Option<(u64, String)>>;
    /// What the person clicked, turned or typed in the live view.
    fn input(&self, input: Value) -> BoxFuture<'_, Result<(), String>>;
}

/// Send the picture of `screen` to the host until the task is dropped or the line closes.
pub(crate) async fn stream(screen: Arc<dyn LiveScreen>, out: mpsc::Sender<Msg>) {
    let mut last: Option<u64> = None;
    loop {
        if let Some((fingerprint, data)) = screen.look().await
            && last != Some(fingerprint)
        {
            last = Some(fingerprint);
            let frame = Msg::Stream {
                id: LIVE_STREAM.to_owned(),
                kind: LIVE_SCREEN.to_owned(),
                data,
            };
            if out.send(frame).await.is_err() {
                return;
            }
        }
        tokio::time::sleep(LIVE_EVERY).await;
    }
}
