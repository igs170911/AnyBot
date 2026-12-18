//! The live view of the host's screen against the fake screen.

use std::sync::Arc;
use std::time::Duration;

use anybot_screen::test_support::FakeScreen;
use anybot_screen::{NotReady, Status};
use anybot_store::HOST_ID;
use tokio::sync::mpsc;

use super::pump;
use crate::api::live_ws::Down;
use crate::state::AppState;
use crate::test_support::{temp_db, vault_of};

fn start(name: &str) -> (FakeScreen, AppState) {
    let db = temp_db(name);
    let fake = FakeScreen::demo();
    let state =
        AppState::new(db.clone(), vault_of(&db)).with_screen_backend(Arc::new(fake.clone()));
    (fake, state)
}

async fn open(state: &AppState) -> (mpsc::Receiver<Down>, tokio::task::JoinHandle<()>) {
    let host = state.db().get_machine(HOST_ID).await.ok().flatten();
    let (tx, rx) = mpsc::channel(1);
    let m = host.unwrap_or_else(|| unreachable!("the host is a machine"));
    (rx, tokio::spawn(pump(state.clone(), m, None, tx)))
}

fn named(item: &Down) -> String {
    match item {
        Down::State(v) => format!("state {v}"),
        Down::Frame(_) => "frame".to_owned(),
    }
}

async fn next(rx: &mut mpsc::Receiver<Down>, wait: Duration) -> Option<Down> {
    tokio::time::timeout(wait, rx.recv()).await.ok().flatten()
}

// NFR-scr-2
#[tokio::test]
async fn the_state_is_sent_once_and_nothing_is_looked_at_for_it() {
    let (fake, state) = start("live_looks");
    let (mut rx, task) = open(&state).await;
    assert!(named(&next(&mut rx, Duration::from_secs(5)).await.unwrap()).contains("state"));
    // the picture is the video's business, and nobody has asked for it: no pictures, no looks
    assert!(next(&mut rx, Duration::from_millis(800)).await.is_none());
    assert_eq!(fake.looks(), 0);
    drop(rx);
    let _ = tokio::time::timeout(Duration::from_secs(5), task).await;
}

// FR-scr-24
#[tokio::test]
async fn a_screen_that_is_not_ready_says_why_and_is_not_looked_at() {
    let (fake, state) = start("live_not_ready");
    fake.set_status(Status::NotReady(NotReady::new("permission")));
    let (mut rx, task) = open(&state).await;
    let first = named(&next(&mut rx, Duration::from_secs(5)).await.unwrap());
    assert!(
        first.contains("permission") && first.contains("\"ready\":false"),
        "{first}"
    );
    assert!(next(&mut rx, Duration::from_millis(800)).await.is_none());
    assert_eq!(fake.looks(), 0);
    drop(rx);
    let _ = task.await;
}

// FR-mach-23, FR-scr-24
#[tokio::test]
async fn a_hand_without_a_screen_or_offline_is_told_so_and_nothing_is_watched() {
    let (_fake, state) = start("live_hand");
    let nas = state
        .db()
        .add_machine(
            "nas".into(),
            "k".into(),
            "f".into(),
            anybot_machine::Caps::here(false, false, true).to_json(),
            "0.1.0".into(),
        )
        .await
        .unwrap();
    let with = state
        .db()
        .add_machine(
            "studio".into(),
            "k2".into(),
            "f2".into(),
            anybot_machine::Caps::here(true, false, true).to_json(),
            "0.1.0".into(),
        )
        .await
        .unwrap();
    for (id, screen) in [(nas, false), (with, true)] {
        let m = state.db().get_machine(id).await.unwrap().unwrap();
        let (tx, mut rx) = mpsc::channel(1);
        let task = tokio::spawn(pump(state.clone(), m, None, tx));
        let first = named(&next(&mut rx, Duration::from_secs(5)).await.unwrap());
        assert!(first.contains(&format!("\"screen\":{screen}")), "{first}");
        // not connected: not ready, so no picture
        assert!(first.contains("\"ready\":false"), "{first}");
        assert!(next(&mut rx, Duration::from_millis(800)).await.is_none());
        drop(rx);
        let _ = task.await;
    }
    assert_eq!(state.hub().viewers(with), 0);
}
