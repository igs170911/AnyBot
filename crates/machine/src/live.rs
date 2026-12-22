//! The hand's side of the live view of its screen: while the host says someone watches, the screen is
//! encoded as H.264 and goes over as binary frames (FR-scr-14, NFR-scr-2); the person's input is done at once.

use std::collections::HashMap;
use std::sync::Arc;

use anybot_tools::BoxFuture;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::task::{AbortHandle, JoinSet};

use crate::Msg;
use crate::proto::{LIVE_BROWSER, LIVE_STREAM};

/// What the hand shows of its screen and lets the person do on it; the screen crate is behind it.
pub trait LiveScreen: Send + Sync {
    /// Encode the screen and send it as binary frames (see [`crate::video_frame`]) into `out` until the task
    /// is dropped. The first frame is a key picture. Returns when the screen cannot be shown.
    fn video(&self, out: mpsc::Sender<Vec<u8>>) -> BoxFuture<'_, ()>;
    /// What the person clicked, turned or typed in the live view.
    fn input(&self, input: Value) -> BoxFuture<'_, Result<(), String>>;
}

/// What the hand shows of the tabs of its browser and lets the person do in them; the browser crate is behind it.
pub trait LiveBrowser: Send + Sync {
    /// Send the events of the tab the Bot works in for `thread` (`state`, `frame`) until `out` is closed.
    fn follow(&self, thread: i64, out: mpsc::Sender<(&'static str, Value)>) -> BoxFuture<'_, ()>;
    /// What the person clicked, turned or typed in the live view of that tab.
    fn input(&self, thread: i64, input: Value) -> BoxFuture<'_, Result<(), String>>;
    /// Delete the browser profiles of every Bot not in `alive` (the host deleted it).
    fn keep_bots(&self, alive: Vec<i64>) -> BoxFuture<'_, ()> {
        let _ = alive;
        Box::pin(async {})
    }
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

/// Where a hand sends what a watched screen or tab makes: messages, and binary video frames.
pub(crate) struct Sinks<'a> {
    pub out: &'a mpsc::Sender<Msg>,
    pub media: &'a mpsc::Sender<Vec<u8>>,
}

impl Watching {
    /// The host says to start (`on`) or stop sending the screen, or the tab of `thread`.
    pub(crate) fn set(
        &mut self,
        (on, thread): (bool, Option<i64>),
        (screen, tab): (&Looks<dyn LiveScreen>, &Looks<dyn LiveBrowser>),
        sinks: &Sinks<'_>,
    ) {
        let out = sinks.out;
        match thread {
            None => {
                self.screen.abort_all();
                if let (true, Some(screen)) = (on, screen) {
                    let (screen, media) = (screen.clone(), sinks.media.clone());
                    self.screen.spawn(async move { screen.video(media).await });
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

/// What the person does in the live views, each view's in the order it came: a release is never done before its press.
#[derive(Default)]
pub(crate) struct Inputs {
    to: HashMap<Option<i64>, mpsc::UnboundedSender<Value>>,
}

impl Inputs {
    /// Do `input` on the screen, or in the tab of `thread`, after the ones given before it.
    pub fn give(
        &mut self,
        input: Value,
        thread: Option<i64>,
        (screen, tab): (&Looks<dyn LiveScreen>, &Looks<dyn LiveBrowser>),
        running: &mut JoinSet<()>,
    ) {
        let to = self.to.entry(thread).or_insert_with(|| {
            let (tx, mut rx) = mpsc::unbounded_channel::<Value>();
            let (screen, tab) = (screen.clone(), tab.clone());
            running.spawn(async move {
                while let Some(input) = rx.recv().await {
                    // the host has answered the page already: an input that fails here is only not done
                    let _ = match (thread, &screen, &tab) {
                        (None, Some(screen), _) => screen.input(input).await,
                        (Some(t), _, Some(tab)) => tab.input(t, input).await,
                        _ => Ok(()),
                    };
                }
            });
            tx
        });
        let _ = to.send(input);
    }
}
