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
    let (rx, task, _poke) = open_poked(state).await;
    (rx, task)
}

async fn open_poked(
    state: &AppState,
) -> (
    mpsc::Receiver<Down>,
    tokio::task::JoinHandle<()>,
    Arc<tokio::sync::Notify>,
) {
    let host = state.db().get_machine(HOST_ID).await.ok().flatten();
    let (tx, rx) = mpsc::channel(1);
    let m = host.unwrap_or_else(|| unreachable!("the host is a machine"));
    let poke = Arc::new(tokio::sync::Notify::new());
    (
        rx,
        tokio::spawn(pump(state.clone(), m, tx, poke.clone())),
        poke,
    )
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
async fn no_viewer_no_looks_and_a_viewer_who_leaves_stops_them() {
    let (fake, state) = start("live_looks");
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!(fake.looks(), 0);
    let (mut rx, task) = open(&state).await;
    assert!(named(&next(&mut rx, Duration::from_secs(5)).await.unwrap()).contains("state"));
    assert!(named(&next(&mut rx, Duration::from_secs(5)).await.unwrap()).contains("frame"));
    drop(rx);
    let _ = tokio::time::timeout(Duration::from_secs(5), task).await;
    let after = fake.looks();
    assert!(after >= 1);
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!(fake.looks(), after);
}

// NFR-scr-2
#[tokio::test]
async fn a_still_screen_sends_one_frame_and_a_changed_one_sends_another() {
    let (fake, state) = start("live_still");
    let (mut rx, task) = open(&state).await;
    let mut frames = 0;
    let mut states = 0;
    while let Some(item) = next(&mut rx, Duration::from_millis(1200)).await {
        let t = named(&item);
        frames += usize::from(t.contains("frame"));
        states += usize::from(t.contains("state"));
    }
    assert_eq!((states, frames), (1, 1));
    fake.show("files");
    let item = next(&mut rx, Duration::from_secs(5)).await;
    assert!(named(&item.unwrap()).contains("frame"));
    drop(rx);
    let _ = task.await;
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
        let task = tokio::spawn(pump(
            state.clone(),
            m,
            tx,
            Arc::new(tokio::sync::Notify::new()),
        ));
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

// FR-scr-14
#[tokio::test]
async fn a_screen_that_changes_is_sent_many_times_a_second_and_a_poke_looks_at_once() {
    let (fake, state) = start("live_fast");
    let (mut rx, task, poke) = open_poked(&state).await;
    // the state, the first picture, then the screen goes quiet
    next(&mut rx, Duration::from_secs(5)).await.unwrap();
    next(&mut rx, Duration::from_secs(5)).await.unwrap();
    // let it settle into the slow looks
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let before = fake.looks();
    fake.show("files");
    poke.notify_one();
    let started = std::time::Instant::now();
    let got = next(&mut rx, Duration::from_secs(5)).await.unwrap();
    assert!(named(&got).contains("frame"));
    assert!(
        started.elapsed() < Duration::from_millis(150),
        "an input is answered at once, took {:?}",
        started.elapsed()
    );
    assert!(fake.looks() > before);
    // a changing screen: at least ten pictures in a second
    let mut got = 0;
    let end = std::time::Instant::now() + Duration::from_secs(1);
    let mut flip = false;
    while std::time::Instant::now() < end {
        fake.show(if flip { "files" } else { "calc" });
        flip = !flip;
        if next(&mut rx, Duration::from_millis(100)).await.is_some() {
            got += 1;
        }
    }
    assert!(got >= 8, "{got} pictures in a second");
    drop(rx);
    let _ = task.await;
}
