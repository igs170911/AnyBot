//! Pointing without clicking: hover, long press, and where the pointer is in the report.

use std::time::Instant;

use anybot_screen::{Act, Button};
use serde_json::json;

use crate::support::open_world;

#[tokio::test]
async fn hover_moves_the_pointer_onto_the_element_and_presses_nothing() {
    let w = open_world("screen-hover").await;
    w.shot().await;
    let out = w.call(json!({"action": "hover", "name": "1"})).await;
    assert!(out.text.contains("游標停在"), "{}", out.text);
    // b1 is at (20,80) 60x40: its middle
    assert!(matches!(
        w.fake.acts().as_slice(),
        [Act::Move { at: (50, 100) }]
    ));
}

#[tokio::test]
async fn long_press_holds_the_button_for_the_time_asked_then_lets_go() {
    let w = open_world("screen-long-press").await;
    w.shot().await;
    let started = Instant::now();
    let out = w
        .call(json!({"action": "long_press", "name": "1", "ms": 300, "button": "right"}))
        .await;
    assert!(started.elapsed().as_millis() >= 300, "it was not held");
    assert!(
        out.text.contains("按住") && out.text.contains("300"),
        "{}",
        out.text
    );
    assert!(matches!(
        w.fake.acts().as_slice(),
        [
            Act::Press {
                at: (50, 100),
                button: Button::Right,
                down: true,
                ..
            },
            Act::Press {
                at: (50, 100),
                button: Button::Right,
                down: false,
                ..
            },
        ]
    ));
}

#[tokio::test]
async fn a_long_press_is_held_between_200ms_and_5s() {
    let w = open_world("screen-long-press-clamp").await;
    w.shot().await;
    let started = Instant::now();
    let out = w
        .call(json!({"action": "long_press", "name": "1", "ms": 1}))
        .await;
    assert!(started.elapsed().as_millis() >= 200);
    assert!(out.text.contains("200"), "{}", out.text);
}

#[tokio::test]
async fn the_report_says_where_the_pointer_is_in_the_pictures_pixels() {
    let w = open_world("screen-cursor").await;
    assert!(!w.shot().await.text.contains("游標在"));
    // the 1280 wide screen is shown at 1280 (scale 1.0): (640, 400) stays (640, 400) in the picture
    w.fake.set_cursor(Some((640, 400)));
    let out = w.shot().await;
    assert!(out.text.contains("游標在 (640, 400)"), "{}", out.text);
}
