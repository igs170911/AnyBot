//! Watching the tab of a hand's browser from the host: its events come only while someone watches, they are told apart
//! from the screen's, and the person's input reaches the hand's tab (FR-br-13, FR-br-14, FR-mach-8).

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anybot_machine::{LiveBrowser, LiveWatch};
use anybot_tools::BoxFuture;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::support::connected_tabs;

/// A browser with a tab for conversation 1: it says what it shows when followed, and keeps the input.
#[derive(Default)]
struct Tabs {
    followed: Mutex<Vec<i64>>,
    inputs: Mutex<Vec<(i64, Value)>>,
    kept: Mutex<Vec<Vec<i64>>>,
}

impl LiveBrowser for Tabs {
    fn follow(&self, thread: i64, out: mpsc::Sender<(&'static str, Value)>) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            self.followed
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(thread);
            let _ = out
                .send(("state", json!({"live": true, "title": "shop"})))
                .await;
            let _ = out
                .send(("frame", json!({"data": "AAAA", "w": 8, "h": 6})))
                .await;
            out.closed().await;
        })
    }

    fn input(&self, thread: i64, input: Value) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async move {
            self.inputs
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((thread, input));
            Ok(())
        })
    }

    fn keep_bots(&self, alive: Vec<i64>) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            self.kept
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(alive);
        })
    }
}

/// The lists of Bots the hand was told, once there are `n`.
async fn kept(tabs: &Tabs, n: usize) -> Vec<Vec<i64>> {
    for _ in 0..50 {
        let k = tabs
            .kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if k.len() >= n {
            return k;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    tabs.kept
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

// #554: a hand is told which Bots there are when it connects and when one is deleted, and keeps only their profiles
#[tokio::test]
async fn the_hand_is_told_which_bots_there_are_at_every_connection_and_deletion() {
    let tabs = Arc::new(Tabs::default());
    let c = connected_tabs("tab-bots", tabs.clone()).await;
    let first = kept(&tabs, 1).await;
    assert_eq!(first[0], vec![c.bot]);
    assert!(c.rig.db.delete_bot(c.bot).await.unwrap());
    c.rig.hub.send_bots().await;
    let after = kept(&tabs, 2).await;
    assert_eq!(after[1], Vec::<i64>::new());
}

async fn next(w: &mut LiveWatch) -> Option<Value> {
    let text = tokio::time::timeout(Duration::from_secs(5), w.next())
        .await
        .ok()??;
    serde_json::from_str(&text).ok()
}

// FR-br-13
#[tokio::test]
async fn the_events_of_a_tab_reach_the_page_that_watches_it_and_stop_with_it() {
    let tabs = Arc::new(Tabs::default());
    let c = connected_tabs("tab-watch", tabs.clone()).await;
    // nobody watches: the hand does not follow
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(tabs.followed.lock().unwrap().is_empty());
    let mut w = c.rig.hub.watch_tab(c.machine, 7).await.unwrap();
    let first = next(&mut w).await.unwrap();
    assert_eq!(first["event"], "state");
    assert_eq!(first["body"]["title"], "shop");
    assert_eq!(next(&mut w).await.unwrap()["event"], "frame");
    assert_eq!(*tabs.followed.lock().unwrap(), vec![7]);
    // the screen is another picture: it has no viewers
    assert_eq!(c.rig.hub.viewers(c.machine), 0);
}

// FR-br-14
#[tokio::test]
async fn input_reaches_the_tab_of_the_conversation() {
    let tabs = Arc::new(Tabs::default());
    let c = connected_tabs("tab-input", tabs.clone()).await;
    let key = json!({"type": "key", "key": "a"});
    c.rig
        .hub
        .live_input(c.machine, Some(7), key.clone())
        .await
        .unwrap();
    for _ in 0..50 {
        if !tabs.inputs.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(*tabs.inputs.lock().unwrap(), vec![(7, key)]);
}
