//! Watching the screen of a hand from the host: the picture comes only while someone watches, and the person's input reaches the hand (FR-scr-14, FR-scr-15).

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anybot_machine::LiveScreen;
use anybot_tools::BoxFuture;
use serde_json::{Value, json};

use super::support::connected_live;

/// A screen that is a word; `look` counts how often it was looked at.
#[derive(Default)]
struct Pane {
    shows: Mutex<String>,
    looks: Mutex<u32>,
    inputs: Mutex<Vec<Value>>,
}

impl LiveScreen for Pane {
    fn look(&self) -> BoxFuture<'_, Option<(u64, String)>> {
        Box::pin(async move {
            *self.looks.lock().unwrap_or_else(PoisonError::into_inner) += 1;
            let text = self
                .shows
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            let sum = text
                .bytes()
                .fold(0u64, |h, b| h.wrapping_mul(31).wrapping_add(u64::from(b)));
            Some((sum, json!({ "data": text }).to_string()))
        })
    }

    fn input(&self, input: Value) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async move {
            self.inputs
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(input);
            Ok(())
        })
    }
}

impl Pane {
    fn show(&self, text: &str) {
        text.clone_into(&mut self.shows.lock().unwrap_or_else(PoisonError::into_inner));
    }
    fn looks(&self) -> u32 {
        *self.looks.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

async fn frame(w: &mut anybot_machine::LiveWatch, wait: Duration) -> Option<String> {
    tokio::time::timeout(wait, w.next()).await.ok().flatten()
}

// NFR-scr-2
#[tokio::test]
async fn watch_streams_and_unwatch_stops() {
    let pane = Arc::new(Pane::default());
    pane.show("calc");
    let c = connected_live("live-watch", pane.clone()).await;
    // nobody watches: the hand does not look
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!(pane.looks(), 0);
    let mut w = c.rig.hub.watch(c.machine).await.unwrap();
    assert_eq!(c.rig.hub.viewers(c.machine), 1);
    let first = frame(&mut w, Duration::from_secs(5)).await.unwrap();
    assert!(first.contains("calc"));
    // the same picture is not sent again, a new one is
    assert!(frame(&mut w, Duration::from_millis(900)).await.is_none());
    pane.show("files");
    assert!(
        frame(&mut w, Duration::from_secs(5))
            .await
            .unwrap()
            .contains("files")
    );
    // the last one to leave stops it
    drop(w);
    assert_eq!(c.rig.hub.viewers(c.machine), 0);
    tokio::time::sleep(Duration::from_millis(500)).await;
    let then = pane.looks();
    tokio::time::sleep(Duration::from_millis(900)).await;
    assert_eq!(pane.looks(), then);
}

// NFR-scr-2
#[tokio::test]
async fn a_second_page_gets_a_picture_at_once_and_the_first_leaving_does_not_stop_it() {
    let pane = Arc::new(Pane::default());
    pane.show("calc");
    let c = connected_live("live-two", pane.clone()).await;
    let mut a = c.rig.hub.watch(c.machine).await.unwrap();
    assert!(frame(&mut a, Duration::from_secs(5)).await.is_some());
    let mut b = c.rig.hub.watch(c.machine).await.unwrap();
    assert!(frame(&mut b, Duration::from_secs(5)).await.is_some());
    drop(a);
    assert_eq!(c.rig.hub.viewers(c.machine), 1);
    pane.show("files");
    assert!(frame(&mut b, Duration::from_secs(5)).await.is_some());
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

// FR-scr-14
#[tokio::test]
async fn a_still_screen_is_looked_at_slowly_and_an_input_makes_it_look_at_once() {
    let pane = Arc::new(Pane::default());
    pane.show("calc");
    let c = connected_live("live-poke", pane.clone()).await;
    let mut w = c.rig.hub.watch(c.machine).await.unwrap();
    assert!(frame(&mut w, Duration::from_secs(5)).await.is_some());
    // it settles: the looks come far apart now
    tokio::time::sleep(Duration::from_millis(1500)).await;
    pane.show("files");
    let started = std::time::Instant::now();
    c.rig
        .hub
        .live_input(c.machine, None, json!({"type": "key", "key": "a"}))
        .await
        .unwrap();
    let got = frame(&mut w, Duration::from_secs(5)).await.unwrap();
    assert!(got.contains("files"));
    assert!(
        started.elapsed() < Duration::from_millis(200),
        "answered after {:?}",
        started.elapsed()
    );
}
