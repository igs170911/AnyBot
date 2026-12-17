//! An action that did nothing (M6-polish.3b): it is told so, the same action is not sent again onto the same screen,
//! and a batch stops there.

use anybot_screen::Act;
use proptest::prelude::*;
use serde_json::{Value, json};

use crate::support::open_world;

fn steps(list: &Value) -> Value {
    json!({"action": "batch", "steps": list})
}

const NO_EFFECT: &str = "沒看到任何效果";
const REPEAT: &str = "剛才同一個動作沒有效果";

#[tokio::test]
async fn an_action_that_changed_nothing_is_not_sent_again_until_the_screen_moves() {
    let w = open_world("idle-repeat").await;
    w.shot().await;
    let enter = json!({"action": "key", "key": "Enter"});
    let first = w.call(enter.clone()).await;
    assert!(
        first.text.contains(NO_EFFECT) && !first.is_error,
        "{}",
        first.text
    );
    let sent = w.fake.acts().len();
    // the same action onto the same screen: nothing is sent
    for _ in 0..3 {
        let again = w.call(enter.clone()).await;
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
    let back = w.call(enter).await;
    assert!(!back.text.contains(REPEAT), "{}", back.text);
    assert_eq!(w.fake.acts().len(), sent + 2);
}

#[tokio::test]
async fn the_screen_moving_by_itself_between_the_two_lets_the_repeat_through() {
    let w = open_world("idle-moved").await;
    w.shot().await;
    let enter = json!({"action": "key", "key": "Enter"});
    assert!(w.call(enter.clone()).await.text.contains(NO_EFFECT));
    w.fake.show("files");
    let again = w.call(enter).await;
    assert!(!again.text.contains(REPEAT), "{}", again.text);
}

#[tokio::test]
async fn actions_that_may_show_nothing_are_never_called_failed_nor_held_back() {
    let w = open_world("idle-quiet").await;
    w.shot().await;
    for args in [
        json!({"action": "key", "key": "ctrl+c"}),
        json!({"action": "key", "key": "ctrl+c"}),
        json!({"action": "hover", "name": "1"}),
        json!({"action": "hover", "name": "1"}),
    ] {
        let out = w.call(args.clone()).await;
        assert!(!out.is_error, "{args}: {}", out.text);
        assert!(
            !out.text.contains(NO_EFFECT) && !out.text.contains(REPEAT),
            "{args}: {}",
            out.text
        );
    }
}

#[tokio::test]
async fn a_batch_stops_at_the_step_that_changed_nothing() {
    let w = open_world("idle-batch").await;
    w.shot().await;
    let out = w
        .call(steps(&json!([
            {"action": "click", "name": "2"},
            {"action": "key", "key": "Enter"},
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
    let clicks = w
        .fake
        .acts()
        .iter()
        .filter(|a| matches!(a, Act::Click { .. }))
        .count();
    assert_eq!(clicks, 1);
}

fn op(i: u8) -> Value {
    match i % 5 {
        0 => json!({"action": "click", "name": "1"}),
        1 => json!({"action": "click", "name": "2"}),
        2 => json!({"action": "key", "key": "Enter"}),
        3 => json!({"action": "scroll", "direction": "down"}),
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
