//! Watching the tab of a hand's browser from the host: its events come only while someone watches, they are told apart
//! from the screen's, and the person's input reaches the hand's tab (FR-br-13, FR-br-14, FR-mach-8).

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anybot_machine::{LiveBrowser, LiveWatch};
use anybot_tools::{BoxFuture, Curator};
use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::support::connected_tabs;

/// A browser with a tab for conversation 1: it says what it shows when followed, and keeps the input.
#[derive(Default)]
struct Tabs {
    followed: Mutex<Vec<i64>>,
    inputs: Mutex<Vec<(i64, Value)>>,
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

// FR-br-13
#[tokio::test]
async fn the_host_knows_which_hand_the_bot_used_a_tab_on_until_the_turn_ends() {
    let c = connected_tabs("tab-where", Arc::new(Tabs::default())).await;
    assert!(c.rig.hub.tab_of(c.thread).is_none());
    let (ctx, _stop) = c.ctx("b1");
    // a call of the browser tool ran there (whatever it answered)
    let _ = c.rig.hub.call(c.machine, "browser", json!({}), ctx).await;
    assert_eq!(c.rig.hub.tab_of(c.thread).map(|(m, _)| m), Some(c.machine));
    c.rig.hub.turn_ended(c.bot, c.thread);
    assert!(c.rig.hub.tab_of(c.thread).is_none());
}
