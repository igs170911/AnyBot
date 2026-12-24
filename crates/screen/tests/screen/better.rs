//! What made the tool hard to use on a real desktop (12-24): a page that answers late, a button further down, a window
//! that is open already, a box that was ticked, a key pressed several times.

use std::time::{Duration, Instant};

use anybot_screen::{Act, Element, Rect, WindowInfo};
use serde_json::json;

use crate::support::{World, open_world, world};

/// The world with a pace: 5 ms between two looks.
async fn paced(name: &str) -> World {
    let mut w = open_world(name).await;
    w.pace(Duration::from_millis(5));
    w
}

// INV-screen-5
#[tokio::test]
async fn a_click_whose_page_answers_a_moment_later_is_not_told_to_have_done_nothing() {
    let w = paced("late-click").await;
    w.shot().await;
    w.fake.set_slow(Duration::from_millis(40));
    let out = w
        .call(json!({"action": "click", "name": "Open files"}))
        .await;
    assert!(!out.text.contains("沒看到任何效果"), "{}", out.text);
    assert!(out.text.contains("report.txt"), "{}", out.text);
}

#[tokio::test]
async fn what_a_batch_step_should_bring_is_waited_for() {
    let w = paced("late-expect").await;
    w.fake.show("shop");
    w.shot().await;
    w.fake.show("calc");
    w.shot().await;
    w.fake.set_slow(Duration::from_millis(150));
    let began = Instant::now();
    let out = w
        .call(json!({"action": "batch", "steps": [
            {"action": "key", "key": "Tab"},
            {"action": "click", "name": "Open files", "expect": "report.txt"},
        ]}))
        .await;
    assert!(out.text.contains("report.txt"), "{}", out.text);
    assert!(!out.text.contains("沒有看到「report.txt」"), "{}", out.text);
    assert!(began.elapsed() >= Duration::from_millis(150));
}

fn far(name: &str, y: i32) -> Element {
    Element {
        key: format!("far-{name}"),
        role: "button".into(),
        name: name.into(),
        rect: Rect {
            x: 700,
            y,
            w: 80,
            h: 30,
        },
        app: "calc".into(),
        ..Element::default()
    }
}

#[tokio::test]
async fn a_button_further_down_the_page_is_scrolled_to_and_clicked_by_its_name() {
    let w = open_world("reach").await;
    w.fake.set_far(vec![far("送出訂單", 1100)]);
    assert!(!w.shot().await.text.contains("送出訂單"));
    let out = w.call(json!({"action": "click", "name": "送出訂單"})).await;
    assert!(!out.is_error, "{}", out.text);
    let acts = w.fake.acts();
    assert!(matches!(acts.first(), Some(Act::Scroll { lines, .. }) if *lines > 0));
    // the click is on the button where it is after the scroll
    let Some(Act::Click { at, element, .. }) = acts.last() else {
        panic!("no click: {acts:?}");
    };
    assert!((0..720).contains(&at.1), "{at:?}");
    assert_eq!(element.as_ref().map(|e| e.name.as_str()), Some("送出訂單"));
}

#[tokio::test]
async fn a_button_the_wheel_does_not_bring_is_told_to_be_below_and_nothing_is_clicked() {
    let w = open_world("reach-stuck").await;
    // the fake page ends after nine notches
    w.fake.set_far(vec![far("Too far", 4000)]);
    w.shot().await;
    let out = w.call(json!({"action": "click", "name": "Too far"})).await;
    assert!(
        out.is_error && out.text.contains("在下面看不見的地方"),
        "{}",
        out.text
    );
    assert!(!w.fake.acts().iter().any(|a| matches!(a, Act::Click { .. })));
}

#[tokio::test]
async fn scrolling_to_a_name_stops_where_it_shows() {
    let w = open_world("reach-scroll").await;
    w.fake.set_far(vec![far("Section 9", 1000)]);
    w.shot().await;
    let out = w
        .call(json!({"action": "scroll", "name": "Section 9"}))
        .await;
    assert!(out.text.contains("捲到「Section 9」"), "{}", out.text);
    assert!(out.text.contains("Section 9"), "{}", out.text);
}

#[tokio::test]
async fn the_gate_is_asked_before_the_page_is_scrolled_to_a_name() {
    let w = world("reach-gate").await;
    w.fake.set_far(vec![far("送出訂單", 1100)]);
    w.shot().await;
    *w.judge.deny.lock().unwrap() = Some("不行".into());
    let out = w.call(json!({"action": "click", "name": "送出訂單"})).await;
    assert!(out.is_error && out.text.contains("不行"), "{}", out.text);
    assert!(w.fake.acts().is_empty());
}

fn windows() -> Vec<WindowInfo> {
    let w = |id, app: &str, title: &str| WindowInfo {
        app: app.into(),
        title: title.into(),
        active: id == 1,
        id,
        ..WindowInfo::default()
    };
    vec![
        w(1, "calc", "Calculator"),
        w(2, "files", "Files"),
        w(3, "shop", "Shop"),
    ]
}

fn opened(w: &World) -> usize {
    let acts = w.fake.acts();
    acts.iter()
        .filter(|a| matches!(a, Act::OpenApp { .. }))
        .count()
}

// INV-screen-10
#[tokio::test]
async fn the_window_the_bot_worked_in_is_gone_back_to_and_another_persons_is_not() {
    let w = open_world("switch").await;
    w.fake.set_windows(windows());
    w.shot().await;
    w.call(json!({"action": "click", "name": "1"})).await;
    // the Bot never touched this window: the program is started, as before
    w.call(json!({"action": "open_app", "app": "files"})).await;
    assert_eq!(opened(&w), 1);
    // its own window of calc is there: that one comes back
    let back = w.call(json!({"action": "open_app", "app": "calc"})).await;
    assert!(
        back.text.contains("切到本來就開著的 calc「Calculator」"),
        "{}",
        back.text
    );
    assert!(back.text.contains("最前面的程式：calc"), "{}", back.text);
    assert_eq!(opened(&w), 1);
}

// INV-screen-10
#[tokio::test]
async fn a_title_said_on_purpose_goes_to_that_window_whoever_opened_it() {
    let w = open_world("switch-title").await;
    w.fake.set_windows(windows());
    w.shot().await;
    w.call(json!({"action": "open_app", "app": "files"})).await;
    let back = w
        .call(json!({"action": "open_app", "app": "Calculator"}))
        .await;
    assert!(back.text.contains("最前面的程式：calc"), "{}", back.text);
    assert_eq!(opened(&w), 1);
}

#[tokio::test]
async fn a_window_in_front_already_is_not_told_as_an_action_without_effect() {
    let w = open_world("switch-there").await;
    w.fake.set_windows(windows());
    w.shot().await;
    for _ in 0..2 {
        let out = w
            .call(json!({"action": "open_app", "app": "Calculator"}))
            .await;
        assert!(!out.is_error, "{}", out.text);
        assert!(!out.text.contains("沒看到任何效果"), "{}", out.text);
    }
    assert_eq!(opened(&w), 0);
}

// FR-scr-10
#[tokio::test]
async fn the_gate_is_told_the_program_of_a_window_asked_for_by_its_title() {
    let w = world("switch-gate").await;
    let mut list = windows();
    list[2].title = "My notes".into();
    w.fake.set_windows(list);
    w.shot().await;
    w.call(json!({"action": "open_app", "app": "My notes"}))
        .await;
    let asked = w.judge.args();
    assert!(
        asked
            .iter()
            .any(|a| a["action"] == "operate" && a["app"] == "shop"),
        "{asked:?}"
    );
}

#[tokio::test]
async fn a_key_is_pressed_as_often_as_asked_and_a_sending_one_once() {
    let w = open_world("key-times").await;
    w.shot().await;
    let out = w
        .call(json!({"action": "key", "key": "Down", "amount": 4}))
        .await;
    assert!(out.text.contains("Down 4 次"), "{}", out.text);
    assert_eq!(w.fake.acts().len(), 4);
    w.call(json!({"action": "key", "key": "ctrl-Enter", "amount": 4}))
        .await;
    assert_eq!(w.fake.acts().len(), 5);
    let bad = w.call(json!({"action": "key", "key": "ctrl+nokey"})).await;
    assert!(
        bad.is_error && bad.text.contains("看不懂按鍵「ctrl+nokey」"),
        "{}",
        bad.text
    );
}
