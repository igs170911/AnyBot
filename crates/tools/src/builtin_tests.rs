//! Tests of the built-in tools: the calendar maths, `now` and `wait` with their refusals and stop.

use serde_json::{Value, json};
use tokio::sync::watch;

use super::{builtin_tools, civil, utc_text};
use crate::test_support::setup;
use crate::{Permit, ToolContext, ToolOutput};

async fn run(name: &str, args: Value, stop: watch::Receiver<bool>) -> ToolOutput {
    let s = setup("builtin", 1).await;
    let ctx = ToolContext {
        db: s.db.clone(),
        bot_id: s.bot,
        thread_id: s.thread,
        turn_id: 1,
        step: 1,
        call_id: "c".into(),
        stop,
        permit: Permit::unchecked(),
    };
    let tool = builtin_tools()
        .into_iter()
        .find(|t| t.name() == name)
        .unwrap();
    tool.run(args, ctx).await
}

fn idle() -> watch::Receiver<bool> {
    let (tx, rx) = watch::channel(false);
    // keep the sender alive so the channel never reads as closed
    std::mem::forget(tx);
    rx
}

#[test]
fn the_calendar_handles_leap_days_and_dates_before_1970() {
    assert_eq!(civil(0), (1970, 1, 1));
    assert_eq!(civil(-1), (1969, 12, 31));
    assert_eq!(civil(59), (1970, 3, 1));
    assert_eq!(civil(11_016), (2000, 2, 29), "2000 was a leap year");
    assert_eq!(civil(11_017), (2000, 3, 1));
    assert_eq!(
        civil(-719_468),
        (0, 3, 1),
        "the start of the algorithm's era"
    );
    // 2100 is not a leap year: Feb 28 is followed by Mar 1
    assert_eq!(civil(47_540), (2100, 2, 28));
    assert_eq!(civil(47_541), (2100, 3, 1));
}

#[test]
fn utc_text_pads_fields_and_floors_negative_times() {
    assert_eq!(utc_text(5), "1970-01-01 00:00:05");
    assert_eq!(utc_text(3_661), "1970-01-01 01:01:01");
    assert_eq!(utc_text(-1), "1969-12-31 23:59:59");
    assert_eq!(utc_text(86_400), "1970-01-02 00:00:00");
}

// FR-thr-15
#[test]
fn the_builtin_set_is_now_wait_and_work_notes_with_object_schemas() {
    let tools = builtin_tools();
    let names: Vec<&str> = tools.iter().map(|t| t.name()).collect();
    assert_eq!(names, ["now", "wait", "work_notes"]);
    for t in &tools {
        assert!(!t.description().is_empty());
        assert_eq!(t.schema()["type"], "object");
        assert!(t.category().is_none(), "every Bot may use {}", t.name());
    }
    let wait = &tools[1];
    assert_eq!(wait.schema()["required"], json!(["seconds"]));
    assert!(!wait.notes().is_empty(), "wait points at the terminal");
    assert!(tools[0].notes().is_empty());
}

#[tokio::test]
async fn now_reports_the_current_utc_time_in_a_fixed_shape() {
    let out = run("now", json!({}), idle()).await;
    assert!(!out.is_error);
    let (stamp, zone) = out.text.rsplit_once(' ').unwrap();
    assert_eq!(zone, "UTC");
    assert_eq!(stamp.len(), "2000-01-01 00:00:00".len(), "{stamp}");
    let year: i64 = stamp[..4].parse().unwrap();
    assert!(year >= 2025, "{stamp}");
}

#[tokio::test]
async fn wait_takes_a_number_or_a_number_as_text_and_says_how_long() {
    let out = run("wait", json!({ "seconds": 0 }), idle()).await;
    assert_eq!((out.is_error, out.text.as_str()), (false, "等了 0 秒"));
    let out = run("wait", json!({ "seconds": "0.01" }), idle()).await;
    assert_eq!((out.is_error, out.text.as_str()), (false, "等了 0.01 秒"));
}

#[tokio::test]
async fn wait_refuses_a_missing_negative_or_non_numeric_time() {
    for args in [
        json!({}),
        json!({ "seconds": -1 }),
        json!({ "seconds": "soon" }),
        json!(null),
    ] {
        let out = run("wait", args.clone(), idle()).await;
        assert!(out.is_error, "{args}");
        assert!(out.text.contains("seconds"), "{}", out.text);
    }
}

#[tokio::test]
async fn wait_ends_at_once_when_the_user_already_pressed_stop() {
    let (tx, rx) = watch::channel(false);
    tx.send_replace(true);
    let out = run("wait", json!({ "seconds": 600 }), rx).await;
    assert!(out.is_error && out.text.contains("停止"), "{}", out.text);
}

#[tokio::test]
async fn wait_carries_on_when_the_stop_channel_closes_without_a_stop() {
    let (tx, rx) = watch::channel(false);
    drop(tx);
    let out = run("wait", json!({ "seconds": 0.01 }), rx).await;
    assert!(!out.is_error, "{}", out.text);
}
