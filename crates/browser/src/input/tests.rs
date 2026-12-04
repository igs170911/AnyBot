//! Tests of the hand-over: pausing the Bot's steps while the person drives.

use std::sync::Arc;
use std::time::Duration;

use anybot_tools::ToolContext;
use anybot_tools::test_support::{AllowAll, setup};
use tokio::sync::watch;

use serde_json::json;

use super::mouse;
use crate::pool::Browser;

async fn browser() -> (Browser, ToolContext, watch::Sender<bool>, i64) {
    let s = setup("input-taken", 0).await;
    let b = Browser::new(s.db.clone(), Arc::new(AllowAll));
    let (ctx, stop) = s.ctx("call");
    (b, ctx, stop, s.thread)
}

// FR-br-14
#[tokio::test]
async fn a_step_waits_while_the_person_drives_and_goes_on_when_it_is_handed_back() {
    let (b, ctx, _stop, thread) = browser().await;
    assert!(!b.is_taken(thread));
    b.wait_released(&ctx).await;
    b.set_taken(thread, true);
    assert!(b.is_taken(thread));
    let waiting = tokio::spawn({
        let (b, ctx) = (b.clone(), ctx.clone());
        async move { b.wait_released(&ctx).await }
    });
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(!waiting.is_finished(), "still the person's");
    b.set_taken(thread, false);
    tokio::time::timeout(Duration::from_secs(2), waiting)
        .await
        .expect("goes on after the hand-back")
        .expect("no panic");
}

// FR-br-14
#[tokio::test]
async fn pressing_stop_ends_the_wait() {
    let (b, ctx, stop, thread) = browser().await;
    b.set_taken(thread, true);
    let waiting = tokio::spawn({
        let (b, ctx) = (b.clone(), ctx.clone());
        async move { b.wait_released(&ctx).await }
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    stop.send(true).expect("send stop");
    tokio::time::timeout(Duration::from_secs(2), waiting)
        .await
        .expect("stop ends the wait")
        .expect("no panic");
}

// FR-br-14
#[test]
fn the_mouse_of_the_person_is_a_press_a_release_and_moves_that_drag_when_a_button_is_held() {
    let at = json!({"x": 10.5, "y": 20.0});
    let with = |extra: serde_json::Value| {
        let mut v = at.clone();
        for (k, val) in extra.as_object().cloned().unwrap_or_default() {
            v[k] = val;
        }
        v
    };
    let down = mouse(
        "down",
        &with(json!({"button": "right", "count": 2, "mods": ["ctrl", "shift"]})),
    );
    assert_eq!(down["type"], "mousePressed");
    assert_eq!(
        (down["button"].as_str(), down["buttons"].as_u64()),
        (Some("right"), Some(2))
    );
    assert_eq!(
        (down["clickCount"].as_u64(), down["modifiers"].as_u64()),
        (Some(2), Some(10))
    );
    let up = mouse("up", &with(json!({"button": "left"})));
    assert_eq!(
        (up["type"].as_str(), up["buttons"].as_u64()),
        (Some("mouseReleased"), Some(0))
    );
    assert_eq!(up["clickCount"], 1);
    let drag = mouse("move", &with(json!({"buttons": 1})));
    assert_eq!(
        (drag["type"].as_str(), drag["button"].as_str()),
        (Some("mouseMoved"), Some("left"))
    );
    assert_eq!(drag["clickCount"], 0);
    let hover = mouse("move", &at);
    assert_eq!(hover["button"], "none");
}
