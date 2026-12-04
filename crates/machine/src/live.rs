//! The hand's side of the live view of its screen: while the host says someone watches, the picture goes
//! over about three times a second, and only when it changed (FR-scr-14, NFR-scr-2).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use anybot_tools::BoxFuture;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::task::{AbortHandle, JoinSet};

use crate::Msg;
use crate::proto::{LIVE_BROWSER, LIVE_SCREEN, LIVE_STREAM};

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
}

impl Watching {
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
                    self.screen.spawn(stream(screen.clone(), out.clone()));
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
