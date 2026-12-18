//! An action that did nothing (M6-polish.3b): it is told so, the same action is not sent again onto the same screen,
//! and a batch stops there (not at the wheel, and never at a key).

use anybot_screen::Act;
use proptest::prelude::*;
use serde_json::{Value, json};

use crate::support::{World, open_world};

fn steps(list: &Value) -> Value {
    json!({"action": "batch", "steps": list})
}

const NO_EFFECT: &str = "沒看到任何效果";
const REPEAT: &str = "剛才同一個動作沒有效果";

fn ready() -> Value {
    json!({"action": "click", "name": "Ready"})
}

/// Clicks "Ready" twice: the second changes nothing and is the action that did nothing.
async fn click_ready_twice(w: &World) {
    assert!(!w.call(ready()).await.text.contains(NO_EFFECT));
    let out = w.call(ready()).await;
    assert!(
        out.text.contains(NO_EFFECT) && !out.is_error,
        "{}",
        out.text
    );
}

#[tokio::test]
async fn an_action_that_changed_nothing_is_not_sent_again_until_the_screen_moves() {
    let w = open_world("idle-repeat").await;
    w.shot().await;
    click_ready_twice(&w).await;
    let sent = w.fake.acts().len();
    for _ in 0..3 {
        let again = w.call(ready()).await;
        assert!(
            again.is_error && again.text.contains(REPEAT),
            "{}",
            again.text
        );
    }
    assert_eq!(w.fake.acts().len(), sent);
    // another action is done; once the screen has moved the first one is allowed again
    let other = w.call(json!({"action": "click", "name": "2"})).await;
    assert!(!other.text.contains(NO_EFFECT), "{}", other.text);
    let back = w.call(ready()).await;
    assert!(!back.text.contains(REPEAT), "{}", back.text);
    assert_eq!(w.fake.acts().len(), sent + 2);
}

#[tokio::test]
async fn the_screen_moving_by_itself_between_the_two_lets_the_repeat_through() {
    let w = open_world("idle-moved").await;
    w.shot().await;
    let open = json!({"action": "open_app", "app": "files"});
    w.call(open.clone()).await;
    assert!(w.call(open.clone()).await.text.contains(NO_EFFECT));
    assert!(w.call(open.clone()).await.text.contains(REPEAT));
    w.fake.show("calc");
    let again = w.call(open).await;
    assert!(!again.text.contains(REPEAT), "{}", again.text);
}

#[tokio::test]
async fn keys_are_never_judged_nor_held_back_and_never_stop_a_batch() {
    let w = open_world("idle-keys").await;
    w.shot().await;
    for key in ["ctrl+s", "ctrl+s", "ctrl+c", "BackSpace", "BackSpace"] {
        let out = w.call(json!({"action": "key", "key": key})).await;
        assert!(!out.is_error, "{key}: {}", out.text);
        assert!(
            !out.text.contains(NO_EFFECT) && !out.text.contains(REPEAT),
            "{key}: {}",
            out.text
        );
    }
    assert_eq!(w.fake.acts().len(), 5);
    let out = w
        .call(steps(&json!([
            {"action": "key", "key": "ctrl+s"},
            {"action": "key", "key": "ctrl+s"},
            {"action": "click", "name": "2"},
        ])))
        .await;
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("第 3 步"), "{}", out.text);
    assert_eq!(w.fake.acts().len(), 8);
    // hover too
    for _ in 0..2 {
        let out = w.call(json!({"action": "hover", "name": "1"})).await;
        assert!(!out.text.contains(NO_EFFECT) && !out.text.contains(REPEAT));
    }
}

fn clicks(w: &World) -> usize {
    w.fake
        .acts()
        .iter()
        .filter(|a| matches!(a, Act::Click { .. }))
        .count()
}

#[tokio::test]
async fn a_batch_stops_at_the_click_that_changed_nothing() {
    let w = open_world("idle-batch").await;
    w.shot().await;
    let out = w
        .call(steps(&json!([
            {"action": "click", "name": "2"},
            {"action": "click", "name": "2"},
            {"action": "click", "name": "+"},
        ])))
        .await;
    assert!(out.is_error, "{}", out.text);
    assert!(
        out.text.contains("第 2 步") && out.text.contains(NO_EFFECT),
        "{}",
        out.text
    );
    assert!(!out.text.contains("第 3 步"), "{}", out.text);
    assert_eq!(clicks(&w), 2);
}

#[tokio::test]
async fn a_batch_goes_on_after_a_wheel_that_showed_nothing_but_it_is_told_and_not_repeated() {
    let w = open_world("idle-wheel").await;
    w.shot().await;
    // the fake page has ten notches: 4 x 3 reaches the end, the fifth shows nothing
    let down = json!({"action": "scroll", "direction": "down", "amount": 3});
    let list: Vec<Value> = (0..5)
        .map(|_| down.clone())
        .chain([json!({"action": "click", "name": "2"})])
        .collect();
    let out = w.call(steps(&Value::Array(list))).await;
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text.contains(NO_EFFECT) && out.text.contains("第 6 步"),
        "{}",
        out.text
    );
    assert_eq!(clicks(&w), 1);
    // as a call of its own the same wheel is held back until the screen moves
    let again = w.call(down).await;
    assert!(
        again.text.contains(NO_EFFECT) || again.text.contains(REPEAT),
        "{}",
        again.text
    );
}

fn op(i: u8) -> Value {
    match i % 5 {
        0 => json!({"action": "click", "name": "1"}),
        1 => json!({"action": "click", "name": "2"}),
        2 => ready(),
        3 => json!({"action": "scroll", "direction": "down", "amount": 4}),
        _ => json!({"action": "key", "key": "ctrl+c"}),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    // INV-screen-5
    #[test]
    fn an_action_after_one_that_did_nothing_is_never_sent_while_the_screen_is_the_same_and_always_when_it_moved(
        seq in proptest::collection::vec(0u8..5, 1..12),
    ) {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let w = open_world("idle-prop").await;
            w.shot().await;
            // the action that did nothing and has not been followed by a screen change
            let mut idle: Option<Value> = None;
            for i in seq {
                let args = op(i);
                let before = w.fake.acts().len();
                let out = w.call(args.clone()).await;
                let sent = w.fake.acts().len() - before;
                if idle.as_ref() == Some(&args) {
                    prop_assert!(out.is_error && out.text.contains(REPEAT), "{args}: {}", out.text);
                    prop_assert_eq!(sent, 0);
                } else {
                    prop_assert!(!out.text.contains(REPEAT), "{args}: {}", out.text);
                    prop_assert_eq!(sent, 1);
                    idle = out.text.contains(NO_EFFECT).then_some(args);
                }
            }
            Ok(())
        })?;
    }
}
