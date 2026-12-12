//! A name a look did not reach is looked for through the whole window (12-12 Gmail: the labels used up the walk and
//! the composer's 「Send」, plain on the screen, was "not there"; the model stopped and asked the person).

use anybot_screen::{Act, Element, Rect};
use serde_json::json;

use crate::support::open_world;

fn send() -> Element {
    Element {
        key: "deep-send".into(),
        role: "push button".into(),
        name: "Send".into(),
        rect: Rect {
            x: 600,
            y: 500,
            w: 80,
            h: 30,
        },
        app: "chrome".into(),
        ..Element::default()
    }
}

#[tokio::test]
async fn a_button_past_what_a_look_reads_is_found_by_its_name_and_pressed() {
    let w = open_world("screen-deep").await;
    w.shot().await;
    w.fake.set_deep(vec![send()]);
    let out = w.call(json!({"action": "click", "name": "Send"})).await;
    assert!(!out.is_error, "{}", out.text);
    match w.fake.acts().as_slice() {
        [Act::Click { at, element, .. }] => {
            assert_eq!(*at, (640, 515));
            assert_eq!(element.as_ref().map(|e| e.key.as_str()), Some("deep-send"));
        }
        other => unreachable!("{other:?}"),
    }
    // it has a number now, as any element seen
    let again = w.shot().await;
    assert!(!again.is_error);
}

#[tokio::test]
async fn a_name_found_nowhere_in_the_window_still_says_so_and_nothing_is_pressed() {
    let w = open_world("screen-deep-none").await;
    w.shot().await;
    w.fake.set_deep(vec![send()]);
    let out = w.call(json!({"action": "click", "name": "Discard"})).await;
    assert!(out.is_error && out.text.contains("找不到"), "{}", out.text);
    assert!(w.fake.acts().is_empty());
}
