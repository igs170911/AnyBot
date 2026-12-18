//! Tests of the built-in tools: `now` in the zone in use, and `wait` with their refusals and stop.

use serde_json::{Value, json};
use tokio::sync::watch;

use super::{builtin_tools, now_text};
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
        sees: false,
        more: None,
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

// FR-set-14
#[test]
fn now_is_written_in_the_zone_with_its_name_and_offset() {
    let tp = anybot_core::Zone::named("Asia/Taipei").unwrap();
    // 2026-12-06 23:30:05 UTC
    assert_eq!(
        now_text(&tp, 1_796_599_805_000),
        "2026-12-07 07:30:05 Asia/Taipei (UTC+08:00)"
    );
}

// FR-thr-15
#[test]
fn the_builtin_set_is_now_wait_work_notes_and_react_with_object_schemas() {
    let tools = builtin_tools();
    let names: Vec<&str> = tools.iter().map(|t| t.name()).collect();
    assert_eq!(names, ["now", "wait", "work_notes", "react"]);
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

// FR-set-14
#[tokio::test]
async fn now_reports_the_time_in_the_zone_picked_in_the_settings() {
    let out = run("now", json!({}), idle()).await;
    assert!(!out.is_error);
    assert!(out.text.contains(crate::host_zone().name()), "{}", out.text);
    let year: i64 = out.text[..4].parse().unwrap();
    assert!(year >= 2025, "{}", out.text);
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
