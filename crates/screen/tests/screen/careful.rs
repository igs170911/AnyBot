//! After an action that failed the Bot does not know where its next words go: nothing is typed into whatever has the
//! focus until it looked again (Hanna 12-30 16:28: `ctrl+l` was refused, the address typed next went into a reply box
//! and was posted).

use anybot_screen::Act;
use serde_json::{Value, json};

use crate::support::{World, world};

const TOLD: &str = "上一個動作沒有成功";

/// `args` is refused because the action before it failed, and nothing is sent to the screen.
async fn refused(w: &World, args: Value) {
    let sent = w.fake.acts().len();
    let out = w.call(args.clone()).await;
    assert!(
        out.is_error && out.text.contains(TOLD),
        "{args}: {}",
        out.text
    );
    assert_eq!(w.fake.acts().len(), sent, "{args} was sent");
}

async fn ok(w: &World, args: Value) {
    let out = w.call(args.clone()).await;
    assert!(!out.is_error, "{args}: {}", out.text);
}

fn words() -> Value {
    json!({"action": "type", "text": "threads.com/@someone/replies\n"})
}

// INV-post-4
#[tokio::test]
async fn nothing_is_typed_after_a_failed_action_until_the_screen_was_looked_at() {
    // the parameter was wrong, the action is not known, the element is not there
    let failing = [
        json!({"action": "key", "combo": "ctrl+l"}),
        json!({"action": "hotkey", "key": "ctrl+l"}),
        json!({"action": "click", "name": "Nowhere"}),
    ];
    for (i, wrong) in failing.into_iter().enumerate() {
        let w = world(&format!("careful-{i}")).await;
        w.shot().await;
        let out = w.call(wrong.clone()).await;
        assert!(out.is_error, "{wrong}: {}", out.text);
        refused(&w, words()).await;
        // refused is not looked: it stays so
        refused(&w, words()).await;
        for key in ["Return", "ctrl+Return", "ctrl+v"] {
            refused(&w, json!({"action": "key", "key": key})).await;
        }
        let steps = json!([words(), {"action": "key", "key": "Tab"}]);
        refused(&w, json!({"action": "batch", "steps": steps})).await;
        ok(&w, json!({"action": "screenshot"})).await;
        ok(&w, words()).await;
        let typed = |a: &Act| matches!(a, Act::Type { .. });
        assert_eq!(w.fake.acts().iter().filter(|a| typed(a)).count(), 1);
    }
}

// INV-post-4
#[tokio::test]
async fn an_action_that_works_or_a_look_makes_up_for_the_failed_one() {
    let w = world("careful-again").await;
    w.shot().await;
    let wrong = json!({"action": "key", "combo": "ctrl+l"});
    for then in [
        json!({"action": "key", "key": "ctrl+l"}),
        json!({"action": "click", "name": "Display"}),
        json!({"action": "zoom", "x": 0, "y": 0}),
    ] {
        w.call(wrong.clone()).await;
        ok(&w, then).await;
        ok(&w, words()).await;
    }
    // the step before the words in the same batch counts too
    w.call(wrong).await;
    let steps = json!([{"action": "key", "key": "ctrl+l"}, words()]);
    ok(&w, json!({"action": "batch", "steps": steps})).await;
    // another Bot's failure is its own
    w.call_as(77, 1, json!({"action": "key", "text": "x"}))
        .await;
    ok(&w, words()).await;
}

// INV-post-4
#[tokio::test]
async fn words_for_a_field_the_call_names_go_on_after_a_failure() {
    let w = world("careful-named").await;
    w.shot().await;
    w.call(json!({"action": "click", "name": "Nowhere"})).await;
    let point = json!({"action": "type", "x": 900, "y": 600, "text": "1"});
    refused(&w, point).await;
    ok(
        &w,
        json!({"action": "type", "name": "Display", "text": "1"}),
    )
    .await;
}

// INV-post-4: the wrong parameter of 12-30 and 12-31 is understood, so nothing fails and the words go where they belong
#[tokio::test]
async fn keys_written_as_text_are_pressed_also_in_a_batch() {
    let w = world("careful-keys").await;
    w.shot().await;
    ok(&w, json!({"action": "key", "text": "ctrl+l"})).await;
    ok(&w, words()).await;
    let line = json!({"action": "key", "text": "shift+Return"});
    let steps = json!([line, {"action": "type", "text": "two"}]);
    ok(&w, json!({"action": "batch", "steps": steps})).await;
    let pressed = |a: Act| match a {
        Act::Key { combo } => Some(combo),
        _ => None,
    };
    let keys: Vec<String> = w.fake.acts().into_iter().filter_map(pressed).collect();
    assert_eq!(keys, ["ctrl+l", "shift+Return"]);
    // what may not be in a batch may not be in it this way either, and what is no key is not pressed
    let away = json!([{"action": "key", "text": "alt+Tab"}, words()]);
    let out = w.call(json!({"action": "batch", "steps": away})).await;
    assert!(out.is_error, "{}", out.text);
    let out = w
        .call(json!({"action": "key", "text": "hello there"}))
        .await;
    assert!(out.is_error, "{}", out.text);
    assert_eq!(w.fake.acts().into_iter().filter_map(pressed).count(), 2);
}
