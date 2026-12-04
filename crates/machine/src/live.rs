//! The hand's side of the live view of its screen: while the host says someone watches, the picture goes
//! over as fast as it can be looked at (up to about fifteen times a second), only when it changed, and at once
//! after the person's input (FR-scr-14, NFR-scr-2).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;
use tokio::time::Instant;

use anybot_tools::BoxFuture;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::task::{AbortHandle, JoinSet};

use crate::Msg;
use crate::proto::{LIVE_BROWSER, LIVE_SCREEN, LIVE_STREAM};

/// The shortest time between two looks at a screen somebody watches (about fifteen a second).
const LIVE_GAP: Duration = Duration::from_millis(66);
/// The time between looks once the screen has stayed the same for a while.
const LIVE_IDLE_GAP: Duration = Duration::from_millis(250);
/// How many looks in a row that found the same picture make the screen "still".
const LIVE_STILL_AFTER: u32 = 8;

/// How often a screen that somebody watches is looked at: as fast as [`LIVE_GAP`] while it changes,
/// slower once it stays the same, and fast again when the person did something.
#[derive(Debug, Default)]
pub struct Pace {
    same: u32,
}

impl Pace {
    /// A look found the screen changed (`true`) or the same.
    pub fn looked(&mut self, changed: bool) {
        self.same = if changed {
            0
        } else {
            self.same.saturating_add(1)
        };
    }

    /// The person did something: the screen is about to change.
    pub fn poked(&mut self) {
        self.same = 0;
    }

    /// The time from the start of one look to the start of the next.
    pub fn gap(&self) -> Duration {
        if self.same >= LIVE_STILL_AFTER {
            LIVE_IDLE_GAP
        } else {
            LIVE_GAP
        }
    }

    /// Wait until the next look is due, or until `poke` says the person did something (then `true`).
    pub async fn wait(&mut self, started: Instant, poke: &Notify) -> bool {
        let poked = tokio::select! {
            () = poke.notified() => true,
            () = tokio::time::sleep_until(started + self.gap()) => false,
        };
        if poked {
            self.poked();
        }
        poked
    }
}

/// What the hand shows of its screen and lets the person do on it; the screen crate is behind it.
pub trait LiveScreen: Send + Sync {
    /// The picture now: a number that is the same for the same pixels, and the JSON text the page
    /// gets as a `frame` event. `None` when the screen cannot be looked at now.
    fn look(&self) -> BoxFuture<'_, Option<(u64, String)>>;
    /// What the person clicked, turned or typed in the live view.
    fn input(&self, input: Value) -> BoxFuture<'_, Result<(), String>>;
}

/// Send the picture of `screen` to the host until the task is dropped or the line closes.
pub(crate) async fn stream(screen: Arc<dyn LiveScreen>, out: mpsc::Sender<Msg>, poke: Arc<Notify>) {
    let mut last: Option<u64> = None;
    let mut pace = Pace::default();
    loop {
        let started = Instant::now();
        let mut changed = false;
        if let Some((fingerprint, data)) = screen.look().await
            && last != Some(fingerprint)
        {
            last = Some(fingerprint);
            changed = true;
            let frame = Msg::Stream {
                id: LIVE_STREAM.to_owned(),
                kind: LIVE_SCREEN.to_owned(),
                data,
            };
            if out.send(frame).await.is_err() {
                return;
            }
        }
        pace.looked(changed);
        pace.wait(started, &poke).await;
    }
}

/// What the hand shows of the tabs of its browser and lets the person do in them; the browser crate is behind it.
pub trait LiveBrowser: Send + Sync {
    /// Send the events of the tab the Bot works in for `thread` (`state`, `frame`) until `out` is closed.
    fn follow(&self, thread: i64, out: mpsc::Sender<(&'static str, Value)>) -> BoxFuture<'_, ()>;
    /// What the person clicked, turned or typed in the live view of that tab.
    fn input(&self, thread: i64, input: Value) -> BoxFuture<'_, Result<(), String>>;
}

/// Send the events of the tab of `thread` to the host as stream frames until the task is dropped.
async fn stream_tab(tab: Arc<dyn LiveBrowser>, thread: i64, out: mpsc::Sender<Msg>) {
    let (tx, mut rx) = mpsc::channel(4);
    let forward = async {
        while let Some((event, body)) = rx.recv().await {
            let frame = Msg::Stream {
                id: format!("{LIVE_STREAM}:{thread}"),
                kind: LIVE_BROWSER.to_owned(),
                data: json!({ "event": event, "body": body }).to_string(),
            };
            if out.send(frame).await.is_err() {
                return;
            }
        }
    };
    tokio::select! {
        () = tab.follow(thread, tx) => {}
        () = forward => {}
    }
}

/// A way of looking at the hand, when it has one.
pub(crate) type Looks<T> = Option<Arc<T>>;

/// What a hand is sending the host now because a page watches: its screen, and the tabs of conversations.
#[derive(Default)]
pub(crate) struct Watching {
    screen: JoinSet<()>,
    tabs: JoinSet<()>,
    of: HashMap<i64, AbortHandle>,
    poke: Arc<Notify>,
}

impl Watching {
    /// Ask the screen's stream to look at once (the person did something on it).
    pub(crate) fn poke(&self) -> Arc<Notify> {
        self.poke.clone()
    }

    /// The host says to start (`on`) or stop sending the screen, or the tab of `thread`.
    pub(crate) fn set(
        &mut self,
        (on, thread): (bool, Option<i64>),
        (screen, tab): (&Looks<dyn LiveScreen>, &Looks<dyn LiveBrowser>),
        out: &mpsc::Sender<Msg>,
    ) {
        match thread {
            None => {
                self.screen.abort_all();
                if let (true, Some(screen)) = (on, screen) {
                    self.screen
                        .spawn(stream(screen.clone(), out.clone(), self.poke.clone()));
                }
            }
            Some(thread) => {
                if let Some(old) = self.of.remove(&thread) {
                    old.abort();
                }
                if let (true, Some(tab)) = (on, tab) {
                    let task = stream_tab(tab.clone(), thread, out.clone());
                    self.of.insert(thread, self.tabs.spawn(task));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changing_screen_is_looked_at_fast_and_a_still_one_slowly_until_somebody_acts() {
        let mut pace = Pace::default();
        assert_eq!(pace.gap(), LIVE_GAP);
        for _ in 0..LIVE_STILL_AFTER {
            pace.looked(false);
        }
        assert_eq!(pace.gap(), LIVE_IDLE_GAP);
        pace.looked(true);
        assert_eq!(pace.gap(), LIVE_GAP);
        for _ in 0..LIVE_STILL_AFTER {
            pace.looked(false);
        }
        pace.poked();
        assert_eq!(pace.gap(), LIVE_GAP);
    }

    #[tokio::test]
    async fn a_poke_ends_the_wait_at_once() {
        let mut pace = Pace::default();
        for _ in 0..LIVE_STILL_AFTER {
            pace.looked(false);
        }
        let poke = Notify::new();
        poke.notify_one();
        let t = Instant::now();
        assert!(pace.wait(t, &poke).await);
        assert!(t.elapsed() < Duration::from_millis(50));
        assert_eq!(pace.gap(), LIVE_GAP);
    }
}
