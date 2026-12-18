//! Tests of tool results, the context a tool runs in (progress lines, stop) and clipping.

use std::time::Duration;

use serde_json::{Value, json};

use super::{CUT_NOTE_ROOM, MAX_RESULT_CHARS, clip};
use crate::test_support::setup;
use crate::{BoxFuture, Permit, Tool, ToolContext, ToolOutput};

async fn context(name: &str) -> (ToolContext, tokio::sync::watch::Sender<bool>) {
    let s = setup(name, 1).await;
    let (tx, stop) = tokio::sync::watch::channel(false);
    let ctx = ToolContext {
        db: s.db,
        bot_id: s.bot,
        thread_id: s.thread,
        turn_id: 4,
        step: 2,
        call_id: "call-9".into(),
        stop,
        permit: Permit::unchecked(),
        sees: false,
        more: None,
    };
    (ctx, tx)
}

struct Bare;

impl Tool for Bare {
    fn name(&self) -> &str {
        "bare"
    }
    fn description(&self) -> &str {
        "only the required parts"
    }
    fn schema(&self) -> Value {
        json!({ "type": "object" })
    }
    fn run(&self, _args: Value, _ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async { ToolOutput::ok("done") })
    }
}

#[test]
fn ok_and_error_results_say_which_they_are_and_carry_no_detail() {
    let ok = ToolOutput::ok("fine");
    assert_eq!(
        (ok.text.as_str(), ok.is_error, ok.detail.clone()),
        ("fine", false, None)
    );
    let bad = ToolOutput::error(String::from("broke"));
    assert_eq!(
        (bad.text.as_str(), bad.is_error, bad.detail),
        ("broke", true, None)
    );
}

#[test]
fn detail_is_added_beside_the_text_without_changing_it() {
    let out = ToolOutput::ok("edited").with_detail(json!({ "diff": "+a" }));
    assert_eq!(out.text, "edited");
    assert!(!out.is_error);
    assert_eq!(out.detail, Some(json!({ "diff": "+a" })));
    let failed = ToolOutput::error("no").with_detail(json!(1));
    assert!(failed.is_error && failed.detail.is_some());
    assert_eq!(failed.error_kind, None);
    let typed = ToolOutput::error_with_kind(crate::ToolErrorKind::Transient, "timed out");
    assert!(typed.is_error);
    assert_eq!(typed.error_kind, Some(crate::ToolErrorKind::Transient));
    let tagged = ToolOutput::error("stale").with_error_kind(crate::ToolErrorKind::StaleState);
    assert_eq!(tagged.error_kind, Some(crate::ToolErrorKind::StaleState));
}

#[test]
fn a_tool_with_nothing_declared_has_no_notes_category_or_kind() {
    let t = Bare;
    assert!(t.notes().is_empty());
    assert_eq!((t.category(), t.kind()), (None, None));
}

#[test]
fn a_result_at_the_limit_is_kept_whole_and_one_over_the_room_is_cut() {
    let exact = "字".repeat(MAX_RESULT_CHARS + CUT_NOTE_ROOM);
    assert_eq!(
        clip(&exact),
        exact,
        "a tool's own cut note may run a little over"
    );
    let over = "字".repeat(MAX_RESULT_CHARS + CUT_NOTE_ROOM + 1);
    let cut = clip(&over);
    let (head, note) = cut.split_once('\n').unwrap();
    assert_eq!(head.chars().count(), MAX_RESULT_CHARS);
    assert_eq!(note, crate::words::CLIPPED);
}

#[test]
fn clipping_works_on_characters_not_bytes() {
    let text = "😀".repeat(MAX_RESULT_CHARS + CUT_NOTE_ROOM + 10);
    let cut = clip(&text);
    assert!(cut.starts_with("😀😀"));
    assert!(cut.is_char_boundary(cut.len()));
    assert_eq!(clip(""), "");
}

#[tokio::test]
async fn progress_is_logged_as_an_event_under_the_calls_step() {
    let (ctx, _tx) = context("tool-progress").await;
    let before = ctx.db.tail_seq().await.unwrap();
    ctx.progress("line 1\nline 2").await;
    let events = ctx.db.read_since(before, 10).await.unwrap();
    assert_eq!(events.len(), 1);
    let e = &events[0].data;
    assert_eq!(
        (e.kind.as_str(), e.actor.as_str()),
        ("tool.progress", "bot")
    );
    assert_eq!(
        (e.bot_id, e.thread_id, e.turn_id, e.step),
        (Some(ctx.bot_id), Some(ctx.thread_id), Some(4), Some(2))
    );
    let body: Value = serde_json::from_str(&e.body).unwrap();
    assert_eq!(body, json!({ "id": "call-9", "text": "line 1\nline 2" }));
}

#[tokio::test]
async fn cancelled_resolves_once_stop_is_pressed() {
    let (mut ctx, tx) = context("tool-cancel").await;
    let waiter = tokio::spawn(async move {
        ctx.cancelled().await;
    });
    tx.send_replace(true);
    tokio::time::timeout(Duration::from_secs(5), waiter)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn cancelled_never_resolves_when_nobody_can_press_stop_any_more() {
    let (mut ctx, tx) = context("tool-orphan").await;
    drop(tx);
    let out = tokio::time::timeout(Duration::from_millis(100), ctx.cancelled()).await;
    assert!(out.is_err(), "a closed channel must not look like a stop");
}

#[tokio::test]
async fn a_stop_pressed_before_the_wait_is_seen_at_once() {
    let (mut ctx, tx) = context("tool-early").await;
    tx.send_replace(true);
    tokio::time::timeout(Duration::from_secs(5), ctx.cancelled())
        .await
        .unwrap();
}
