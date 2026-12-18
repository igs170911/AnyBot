//! `batch`: steps done in one go, and when they stop.

use anybot_screen::Act;
use serde_json::{Value, json};

use crate::support::open_world;

fn steps(list: &Value) -> Value {
    json!({"action": "batch", "steps": list})
}

// FR-scr-7
#[tokio::test]
async fn a_batch_does_its_steps_in_order_and_reports_each() {
    let w = open_world("screen-batch").await;
    w.shot().await;
    let out = w
        .call(steps(&json!([
            {"action": "click", "name": "Display"},
            {"action": "type", "name": "Display", "text": "1+2", "expect": "1+2"},
        ])))
        .await;
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text.contains("第 1 步") && out.text.contains("第 2 步"),
        "{}",
        out.text
    );
    assert_eq!(w.fake.typed("disp"), "1+2");
    // the steps and the list in words, no picture (#585)
    assert!(
        out.text.contains("可以操作的元件") && out.detail.is_none(),
        "{}",
        out.text
    );
}

// FR-scr-7
#[tokio::test]
async fn a_step_whose_expected_text_does_not_show_stops_the_rest() {
    let w = open_world("screen-batch-expect").await;
    w.shot().await;
    let out = w
        .call(steps(&json!([
            {"action": "click", "name": "Display", "expect": "never on screen"},
            {"action": "type", "name": "Display", "text": "x"},
        ])))
        .await;
    assert!(out.is_error);
    assert!(
        out.text
            .contains("第 1 步做完，畫面上沒有看到「never on screen」"),
        "{}",
        out.text
    );
    assert_eq!(w.fake.acts().len(), 1);
}

// FR-scr-7
#[tokio::test]
async fn a_batch_stops_when_another_program_comes_to_the_front() {
    let w = open_world("screen-batch-front").await;
    w.shot().await;
    let out = w
        .call(steps(&json!([
            {"action": "click", "name": "Open files"},
            {"action": "click", "name": "report.txt"},
        ])))
        .await;
    assert!(out.is_error);
    assert!(
        out.text.contains("最前面的程式從 calc 換成 files"),
        "{}",
        out.text
    );
    assert_eq!(w.fake.acts().len(), 1);
}

#[tokio::test]
async fn a_step_that_fails_stops_the_rest() {
    let w = open_world("screen-batch-fail").await;
    w.shot().await;
    let out = w
        .call(steps(&json!([
            {"action": "click", "name": "nothing here"},
            {"action": "click", "name": "Display"},
        ])))
        .await;
    assert!(
        out.is_error && out.text.contains("第 1 步沒做成"),
        "{}",
        out.text
    );
    assert!(w.fake.acts().is_empty());
}

// FR-scr-7
#[tokio::test]
async fn a_batch_cannot_switch_programs_and_nothing_is_done_before_that_is_found() {
    let w = open_world("screen-batch-ban").await;
    w.shot().await;
    for bad in [
        json!({"action": "open_app", "app": "files"}),
        json!({"action": "key", "key": "alt+tab"}),
        json!({"action": "key", "key": "super"}),
        json!({"action": "screenshot"}),
    ] {
        let out = w
            .call(steps(&json!([{"action": "click", "name": "Display"}, bad])))
            .await;
        assert!(out.is_error, "{}", out.text);
    }
    assert!(w.fake.acts().is_empty());
}

#[tokio::test]
async fn a_batch_has_two_to_sixteen_steps() {
    let w = open_world("screen-batch-count").await;
    w.shot().await;
    let one = json!([{"action": "click", "name": "Display"}]);
    let many: Vec<Value> = (0..17)
        .map(|_| json!({"action": "click", "name": "Display"}))
        .collect();
    for list in [one, Value::Array(many)] {
        let out = w.call(steps(&list)).await;
        assert!(out.is_error && out.text.contains("2 到 16"), "{}", out.text);
    }
    assert!(w.call(json!({"action": "batch"})).await.is_error);
    // each click is another button: the same click twice onto a screen that did not change would stop it
    let sixteen: Vec<Value> = (0..16)
        .map(|i| json!({"action": "click", "name": if i % 2 == 0 { "1" } else { "2" }}))
        .collect();
    assert!(!w.call(steps(&Value::Array(sixteen))).await.is_error);
    assert!(matches!(w.fake.acts()[0], Act::Click { .. }));
}
