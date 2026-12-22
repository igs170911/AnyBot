//! Watching the screen of a hand from the host: the video comes only while someone watches, and the person's input reaches the hand (FR-scr-14, FR-scr-15).

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anybot_machine::{LiveScreen, parse_video, video_frame};
use anybot_tools::BoxFuture;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::support::connected_live;

/// A screen whose video is a numbered access unit every 20 ms; it counts how often the hand started it and how many run now.
#[derive(Default)]
struct Pane {
    starts: AtomicU32,
    running: AtomicU32,
    inputs: Mutex<Vec<Value>>,
}

struct Running<'a>(&'a AtomicU32);
impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl LiveScreen for Pane {
    fn video(&self, out: mpsc::Sender<Vec<u8>>) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            let n = self.starts.fetch_add(1, Ordering::SeqCst) + 1;
            self.running.fetch_add(1, Ordering::SeqCst);
            let _guard = Running(&self.running);
            // the first one is a key picture
            let mut key = true;
            loop {
                let unit = [0, 0, 0, 1, u8::try_from(n).unwrap_or(0)];
                if out.send(video_frame(key, &unit)).await.is_err() {
                    return;
                }
                key = false;
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
    }

    fn input(&self, input: Value) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async move {
            let slow = input["slow"].as_u64().unwrap_or(0);
            tokio::time::sleep(Duration::from_millis(slow)).await;
            self.inputs
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(input);
            Ok(())
        })
    }
}

async fn unit(w: &mut anybot_machine::LiveWatch) -> Option<(bool, Vec<u8>)> {
    let got = tokio::time::timeout(Duration::from_secs(5), w.next_media())
        .await
        .ok()??;
    parse_video(&got).map(|(key, u)| (key, u.to_vec()))
}

// NFR-scr-2
#[tokio::test]
async fn watch_sends_the_video_as_binary_frames_and_unwatch_stops_it() {
    let pane = Arc::new(Pane::default());
    let c = connected_live("live-watch", pane.clone()).await;
    // nobody watches: the hand does not encode
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(pane.starts.load(Ordering::SeqCst), 0);
    let mut w = c.rig.hub.watch(c.machine).await.unwrap();
    assert_eq!(c.rig.hub.viewers(c.machine), 1);
    let (key, first) = unit(&mut w).await.unwrap();
    assert!(key && first.starts_with(&[0, 0, 0, 1]));
    let (key, _) = unit(&mut w).await.unwrap();
    assert!(!key);
    // the last one to leave stops it
    drop(w);
    assert_eq!(c.rig.hub.viewers(c.machine), 0);
    for _ in 0..50 {
        if pane.running.load(Ordering::SeqCst) == 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(pane.running.load(Ordering::SeqCst), 0);
}

// FR-scr-14
#[tokio::test]
async fn a_page_that_joins_starts_the_video_over_from_a_key_picture_and_the_first_leaving_does_not_stop_it()
 {
    let pane = Arc::new(Pane::default());
    let c = connected_live("live-two", pane.clone()).await;
    let mut a = c.rig.hub.watch(c.machine).await.unwrap();
    assert!(unit(&mut a).await.is_some());
    let mut b = c.rig.hub.watch(c.machine).await.unwrap();
    // the hand started again: the new run is number 2 and begins with a key picture
    loop {
        let (key, u) = unit(&mut b).await.unwrap();
        if u.last() == Some(&2) {
            assert!(key);
            break;
        }
    }
    drop(a);
    assert_eq!(c.rig.hub.viewers(c.machine), 1);
    assert!(unit(&mut b).await.is_some());
    assert_eq!(pane.running.load(Ordering::SeqCst), 1);
}

// FR-scr-15
#[tokio::test]
async fn a_slow_input_is_done_before_the_ones_after_it() {
    let pane = Arc::new(Pane::default());
    let c = connected_live("live-order", pane.clone()).await;
    // the press takes the desktop a while; the release after it does not
    let all: Vec<Value> = [80, 0, 40, 0, 0, 20, 0]
        .iter()
        .enumerate()
        .map(|(n, slow)| json!({"type": "down", "n": n, "slow": slow}))
        .collect();
    for v in &all {
        let sent = c.rig.hub.live_input(c.machine, None, v.clone()).await;
        sent.unwrap();
    }
    for _ in 0..50 {
        if pane.inputs.lock().unwrap().len() == all.len() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(*pane.inputs.lock().unwrap(), all);
}

// FR-scr-15
#[tokio::test]
async fn input_reaches_the_hand() {
    let pane = Arc::new(Pane::default());
    let c = connected_live("live-input", pane.clone()).await;
    let click = json!({"type": "click", "x": 3, "y": 4, "w": 10, "h": 10});
    c.rig
        .hub
        .live_input(c.machine, None, click.clone())
        .await
        .unwrap();
    for _ in 0..50 {
        if !pane.inputs.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(*pane.inputs.lock().unwrap(), vec![click]);
    // a hand that is not there answers at once
    assert!(c.rig.hub.live_input(999, None, json!({})).await.is_err());
}
