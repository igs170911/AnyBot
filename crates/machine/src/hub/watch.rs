//! Watching a hand: the host tells the hand to send the picture of its screen, or of the tab of a
//! conversation, while a page looks at it, and passes the person's input on (FR-scr-14, FR-scr-15, FR-br-13).

use std::sync::Arc;

use serde_json::Value;
use tokio::sync::broadcast::{self, error::RecvError};

use super::{Hub, Live, lock};
use crate::{LIVE_BROWSER, LIVE_STREAM, Msg, words};

/// What the pages watching one picture of a hand are given: the pictures, and how many pages there are.
pub(crate) struct Feed {
    frames: broadcast::Sender<String>,
    /// The binary video frames of the screen (see [`crate::video_frame`]).
    media: broadcast::Sender<Arc<Vec<u8>>>,
    viewers: usize,
}

/// One page watching the screen (or a tab) of a hand. Dropping it is leaving; the last one to leave tells the hand to stop.
pub struct LiveWatch {
    live: Arc<Live>,
    /// `None` is the screen, `Some` the tab of that conversation.
    of: Option<i64>,
    frames: broadcast::Receiver<String>,
    media: broadcast::Receiver<Arc<Vec<u8>>>,
}

impl LiveWatch {
    /// The next picture, as the JSON text of a `frame` event (for a tab, of the event it is: `{"event", "body"}`);
    /// `None` when the hand's session ended.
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

impl LiveWatch {
    /// The next binary frame of the screen's video (see [`crate::parse_video`]); `None` when the hand's session ended.
    /// Frames missed because this was too slow make the hand start over from a key picture.
    pub async fn next_media(&mut self) -> Option<Arc<Vec<u8>>> {
        loop {
            match self.media.recv().await {
                Ok(data) => return Some(data),
                Err(RecvError::Lagged(_)) => {
                    // frames were lost, so what follows cannot be played: the hand starts over from a key picture
                    let on = Msg::Watch {
                        on: true,
                        thread: self.of,
                    };
                    let _ = self.live.out.try_send(on);
                }
                Err(RecvError::Closed) => return None,
            }
        }
    }
}

impl Drop for LiveWatch {
    fn drop(&mut self) {
        let mut feeds = lock(&self.live.feeds);
        let Some(feed) = feeds.get_mut(&self.of) else {
            return;
        };
        feed.viewers = feed.viewers.saturating_sub(1);
        if feed.viewers == 0 {
            let _ = self.live.out.try_send(Msg::Watch {
                on: false,
                thread: self.of,
            });
        }
    }
}

/// Whether a stream frame of `kind` is a picture for the pages.
pub(super) fn is_live(kind: &str) -> bool {
    kind == LIVE_BROWSER
}

/// Give the binary frame `data` of the screen's video to the pages watching the screen.
pub(super) fn deliver_media(live: &Live, data: Vec<u8>) {
    if let Some(feed) = lock(&live.feeds).get(&None) {
        let _ = feed.media.send(Arc::new(data));
    }
}

/// Give the frame `data` of stream `id` to the pages watching what it shows.
pub(super) fn deliver(live: &Live, id: &str, kind: &str, data: String) {
    let of = if kind == LIVE_BROWSER {
        let thread = id
            .strip_prefix(LIVE_STREAM)
            .and_then(|r| r.strip_prefix(':'));
        match thread.and_then(|t| t.parse().ok()) {
            Some(t) => Some(t),
            None => return,
        }
    } else {
        None
    };
    if let Some(feed) = lock(&live.feeds).get(&of) {
        let _ = feed.frames.send(data);
    }
}

impl Hub {
    async fn watch_of(&self, id: i64, of: Option<i64>) -> Result<LiveWatch, String> {
        let live = self.alive(id).await?;
        let (frames, media) = {
            let mut feeds = lock(&live.feeds);
            let feed = feeds.entry(of).or_insert_with(|| Feed {
                frames: broadcast::channel(4).0,
                media: broadcast::channel(32).0,
                viewers: 0,
            });
            feed.viewers += 1;
            (feed.frames.subscribe(), feed.media.subscribe())
        };
        let watch = LiveWatch {
            live: live.clone(),
            of,
            frames,
            media,
        };
        // every page that joins gets a picture at once, so the hand starts over (from a key picture)
        let on = Msg::Watch {
            on: true,
            thread: of,
        };
        if live.out.send(on).await.is_err() {
            return Err(words::lost(&live.name));
        }
        Ok(watch)
    }

    /// Start watching the screen of the hand `id`; the hand sends its picture from now on.
    pub async fn watch(&self, id: i64) -> Result<LiveWatch, String> {
        self.watch_of(id, None).await
    }

    /// Start watching the tab the Bot works in for `thread` on the hand `id`.
    pub async fn watch_tab(&self, id: i64, thread: i64) -> Result<LiveWatch, String> {
        self.watch_of(id, Some(thread)).await
    }

    /// Whether `watch` is still on the session of the hand `id` (it is not after the hand came back).
    pub fn watching_current(&self, id: i64, watch: &LiveWatch) -> bool {
        lock(&self.inner.live)
            .get(&id)
            .is_some_and(|l| Arc::ptr_eq(l, &watch.live))
    }

    /// How many pages watch the screen of the hand `id`.
    pub fn viewers(&self, id: i64) -> usize {
        lock(&self.inner.live)
            .get(&id)
            .map_or(0, |l| lock(&l.feeds).get(&None).map_or(0, |f| f.viewers))
    }

    /// Give the hand `id` what the person did in the live view of its screen, or of the tab of `thread`.
    pub async fn live_input(
        &self,
        id: i64,
        thread: Option<i64>,
        input: Value,
    ) -> Result<(), String> {
        let live = self.alive(id).await?;
        live.out
            .send(Msg::Input { input, thread })
            .await
            .map_err(|_| words::lost(&live.name))
    }
}
