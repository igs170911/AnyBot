//! The person comes first (M6-polish.4): the Bot waits for them to be still before it sends input, steps aside in the
//! middle of an action or a batch when they move in, and looks again after a wait.

use std::sync::Arc;
use std::time::{Duration, Instant};

use anybot_screen::Activity;
use serde_json::json;

use crate::support::{World, num, open_world};

const SAID: &str = "使用者剛才用過電腦";

/// What the last action spent waiting for the person.
fn yielded(w: &World) -> Duration {
    let t = w.screen.last_timing().unwrap_or_default();
    t.parts()
        .iter()
        .find(|p| p.0 == "yield")
        .map_or(Duration::MAX, |p| p.1)
}

/// A world where the person is watched, with times that do not make a test slow.
async fn watched(name: &str) -> (World, Arc<Activity>) {
    let w = open_world(name).await;
    let a = Arc::new(Activity::with(
        Duration::from_millis(80),
        Duration::from_millis(500),
    ));
    let _ = w.fake.clone().watching(a.clone());
    (w, a)
}

// INV-screen-6
#[tokio::test]
async fn nobody_at_the_desk_means_no_wait_and_no_words() {
    let (w, _a) = watched("person-free").await;
    w.shot().await;
    let out = w.call(json!({"action": "click", "name": "2"})).await;
    assert!(!out.is_error && !out.text.contains(SAID), "{}", out.text);
    assert!(yielded(&w) < Duration::from_millis(5), "{:?}", yielded(&w));
    assert_eq!(w.fake.acts().len(), 1);
}

// INV-screen-6
#[tokio::test]
async fn after_a_person_it_waits_until_they_are_still_and_then_looks_again() {
    let (w, a) = watched("person-wait").await;
    w.shot().await;
    let looks = w.fake.looks();
    a.touch();
    let began = Instant::now();
    let out = w.call(json!({"action": "click", "name": "2"})).await;
    assert!(
        began.elapsed() >= Duration::from_millis(80),
        "waited {:?}",
        began.elapsed()
    );
    assert!(!out.is_error && out.text.contains(SAID), "{}", out.text);
    assert_eq!(w.fake.acts().len(), 1, "the click was sent after the wait");
    // the last look was dropped, so the target was found on a new one
    assert!(
        w.fake.looks() > looks + 1,
        "{} -> {}",
        looks,
        w.fake.looks()
    );
    // the time went to its own part of the timing; the next action has none
    assert!(
        yielded(&w) >= Duration::from_millis(60),
        "{:?}",
        yielded(&w)
    );
    let again = w.call(json!({"action": "click", "name": "1"})).await;
    assert!(!again.text.contains(SAID), "{}", again.text);
    assert!(yielded(&w) < Duration::from_millis(5), "{:?}", yielded(&w));
}

// INV-screen-6
#[tokio::test]
async fn a_person_who_does_not_stop_gets_no_input_and_the_wait_ends() {
    let (w, a) = watched("person-busy").await;
    w.shot().await;
    let hand = {
        let a = a.clone();
        tokio::spawn(async move {
            for _ in 0..80 {
                a.touch();
                tokio::time::sleep(Duration::from_millis(15)).await;
            }
        })
    };
    tokio::time::sleep(Duration::from_millis(20)).await;
    let began = Instant::now();
    let out = w.call(json!({"action": "click", "name": "2"})).await;
    assert!(
        out.is_error && out.text.contains("使用者正在用這台電腦"),
        "{}",
        out.text
    );
    assert!(
        began.elapsed() < Duration::from_millis(1500),
        "{:?}",
        began.elapsed()
    );
    assert!(w.fake.acts().is_empty(), "nothing was sent");
    hand.abort();
}

#[tokio::test]
async fn a_number_from_before_the_wait_is_not_pressed_when_the_screen_changed_meanwhile() {
    let (w, a) = watched("person-stale").await;
    let look = w.shot().await;
    let files = num(&look.text, "Open files");
    assert!(files > 0, "{}", look.text);
    a.touch();
    // the person switched windows while the Bot waited
    let fake = w.fake.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(30)).await;
        fake.show("shop");
    });
    let out = w.call(json!({"action": "click", "id": files})).await;
    assert!(out.is_error, "{}", out.text);
    assert!(out.text.contains(SAID), "{}", out.text);
    assert!(w.fake.acts().is_empty(), "{:?}", w.fake.acts());
}

// INV-screen-7
#[tokio::test]
async fn typing_stops_where_the_person_moved_in_and_says_how_far_it_got() {
    let (w, _a) = watched("person-typing").await;
    w.shot().await;
    w.fake.person_while_typing(3);
    let out = w
        .call(json!({"action": "type", "name": "Display", "text": "hello"}))
        .await;
    assert!(out.is_error, "{}", out.text);
    assert!(
        out.text.contains("3/5") && out.text.contains("已停手"),
        "{}",
        out.text
    );
    assert_eq!(w.fake.typed("disp"), "hel");
}

// INV-screen-7
#[tokio::test]
async fn a_batch_does_not_go_on_with_its_steps_once_the_person_moved_in() {
    let (w, _a) = watched("person-batch").await;
    w.shot().await;
    w.fake.person_after_acts(1);
    let out = w
        .call(json!({"action": "batch", "steps": [
            {"action": "click", "name": "1"},
            {"action": "click", "name": "2"},
            {"action": "click", "name": "+"},
        ]}))
        .await;
    assert!(out.is_error, "{}", out.text);
    assert!(out.text.contains("第 2 步起沒有做"), "{}", out.text);
    assert_eq!(w.fake.acts().len(), 1, "{:?}", w.fake.acts());
}

// INV-screen-7
#[tokio::test]
async fn a_batch_stops_when_typing_in_it_is_left_by_the_person() {
    let (w, _a) = watched("person-batch-typing").await;
    w.shot().await;
    w.fake.person_while_typing(1);
    let out = w
        .call(json!({"action": "batch", "steps": [
            {"action": "type", "name": "Display", "text": "12"},
            {"action": "click", "name": "+"},
        ]}))
        .await;
    assert!(out.is_error && out.text.contains("1/2"), "{}", out.text);
    assert_eq!(w.fake.acts().len(), 1);
}
