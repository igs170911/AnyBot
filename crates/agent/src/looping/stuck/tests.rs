//! Unit tests for stuck detection and structured error recovery hints.

use anybot_core::tool_error::ToolErrorKind;
use proptest::prelude::*;

use super::{Gave, MANY, Stuck, Tracker};

fn failed(text: &str, kind: ToolErrorKind) -> Gave<'_> {
    Gave {
        text,
        failed: true,
        kind: Some(kind),
    }
}

fn gave(text: &str) -> Gave<'_> {
    Gave {
        text,
        ..Gave::default()
    }
}

// FR-loop-9 INV-turn-9
#[test]
fn reading_a_page_by_scrolling_and_looking_closer_is_not_going_round_in_circles() {
    let (scroll, zoom) = (
        r#"{"action":"scroll","amount":5}"#,
        r#"{"action":"zoom","x":300,"y":100}"#,
    );
    let mut t = Tracker::new(3);
    for i in 0..4 {
        t.record_gave("computer", scroll, gave(&format!("new posts {i}")), false);
        assert_eq!(t.verdict(), None);
        t.record_gave("computer", zoom, gave(&format!("text {i}")), false);
        assert_eq!(t.verdict(), None);
    }
    // the end of the page: the same is seen again and again
    for _ in 0..2 {
        t.record_gave("computer", scroll, gave("nothing changed"), false);
        t.record_gave("computer", zoom, gave("the end"), false);
    }
    assert_eq!(t.verdict(), Some(Stuck::Change("stuck_oscillating")));
}

proptest! {
    // INV-turn-9
    #[test]
    fn calls_that_each_show_something_new_are_never_stuck_and_the_same_ones_always_are(
        calls in proptest::collection::vec(0u8..3, 4..24),
        n in 2usize..6,
    ) {
        let mut t = Tracker::new(n);
        for (i, c) in calls.iter().enumerate() {
            t.record_gave("computer", &format!("{{\"n\":{c}}}"), gave(&format!("screen {i}")), false);
            let longest = calls[..=i].iter().rev().take_while(|x| *x == c).count();
            prop_assert!(t.stuck().is_none() || longest >= n * MANY);
        }
        let mut same = Tracker::new(n);
        for _ in 0..n {
            same.record_gave("computer", "{}", gave("the same"), false);
        }
        prop_assert_eq!(same.stuck(), Some("stuck_same_call"));
        // what always looks new and is the same call all the time ends as well
        let mut long = Tracker::new(n);
        for i in 0..n * MANY {
            prop_assert_eq!(long.stuck(), None);
            long.record_gave("computer", "{}", gave(&format!("at {i}")), false);
        }
        prop_assert_eq!(long.stuck(), Some("stuck_same_call"));
    }
}

// INV-early-3
#[test]
fn a_call_being_written_may_repeat_only_the_newest_call_that_goes_the_same_way() {
    let mut t = Tracker::new(3);
    let partial = serde_json::json!({ "action": "batch", "steps": [{ "n": 1 }] });
    assert!(!t.may_repeat("computer", &partial));
    t.record("computer", r#"{"action":"screenshot"}"#, None, false);
    assert!(!t.may_repeat("computer", &partial));
    t.record(
        "computer",
        r#"{"steps":[{"n":1},{"n":2}],"action":"batch"}"#,
        None,
        false,
    );
    assert!(t.may_repeat("computer", &partial));
    assert!(!t.may_repeat("other", &partial));
}

// FR-loop-9
#[test]
fn the_same_call_in_another_key_order_counts_as_the_same() {
    let mut t = Tracker::new(3);
    t.record("shell", r#"{"a":1,"b":{"x":1,"y":2}}"#, None, false);
    t.record("shell", r#"{"b":{"y":2,"x":1},"a":1}"#, None, false);
    assert!(t.nudge().is_some(), "two in a row: a reminder first");
    assert!(t.nudge().is_none(), "only once");
    assert!(t.stuck().is_none());
    t.record("shell", r#"{"a":1,"b":{"x":1,"y":2}}"#, None, false);
    assert_eq!(t.stuck(), Some("stuck_same_call"));
}

#[test]
fn reads_are_reminded_sooner_than_other_calls() {
    let mut t = Tracker::new(5);
    t.record("shell", "{}", None, false);
    t.record("shell", "{}", None, false);
    t.record("shell", "{}", None, false);
    assert!(t.nudge().is_none());
    t.record("shell", "{}", None, false);
    assert!(t.nudge().is_some());
    let mut r = Tracker::new(5);
    r.record("read_file", "{}", None, true);
    r.record("read_file", "{}", None, true);
    assert!(r.nudge().is_some());
}

#[test]
fn a_new_run_of_repeats_is_reminded_again() {
    let mut t = Tracker::new(3);
    t.record("a", "{}", Some("boom"), false);
    t.record("b", "{}", Some("boom"), false);
    assert!(t.nudge().is_none(), "different tools: not the same error");
    t.record("b", "{\"x\":1}", Some("boom"), false);
    assert_eq!(t.nudge(), Some(crate::words::NUDGE_SAME_ERROR));
    t.record("c", "{}", None, false);
    t.record("d", "{}", None, false);
    t.record("d", "{}", None, false);
    assert_eq!(t.nudge(), Some(crate::words::NUDGE_SAME_CALL));
}

// FR-loop-9
#[test]
fn stuck_means_change_the_way_first_and_the_person_only_after_that() {
    let mut t = Tracker::new(3);
    for _ in 0..3 {
        t.record("computer", r#"{"action":"click","id":4}"#, None, false);
    }
    assert!(t.refuses("computer", r#"{"id":4,"action":"click"}"#));
    assert!(!t.refuses("computer", r#"{"action":"click","id":5}"#));
    assert_eq!(t.verdict(), Some(Stuck::Change("stuck_same_call")));
    // the same again (refused, so an error now): the person is asked
    t.record(
        "computer",
        r#"{"action":"click","id":4}"#,
        Some("refused"),
        false,
    );
    assert_eq!(t.verdict(), Some(Stuck::Ask("stuck_same_call")));
    // another way breaks the run: the next time it is a change of way again
    t.record("computer", r#"{"action":"key","key":"Tab"}"#, None, false);
    assert_eq!(t.verdict(), None);
    for _ in 0..3 {
        t.record("shell", "{}", None, false);
    }
    assert_eq!(t.verdict(), Some(Stuck::Change("stuck_same_call")));
}

// FR-loop-9
#[test]
fn consecutive_different_errors_trigger_change_before_asking_the_person() {
    let mut t = Tracker::new(3);
    t.record("computer", r#"{"name":"A"}"#, Some("not found: A"), false);
    t.record("computer", r#"{"name":"B"}"#, Some("not found: B"), false);
    t.record("computer", r#"{"name":"C"}"#, Some("not found: C"), false);
    assert_eq!(t.verdict(), None);
    t.record("computer", r#"{"name":"D"}"#, Some("not found: D"), false);
    assert_eq!(t.verdict(), Some(Stuck::Change("stuck_consecutive_errors")));
    let hint = t.change_hint("stuck_consecutive_errors");
    assert!(hint.contains("not found: A") && hint.contains("not found: D"));
    assert!(
        hint.contains("目標不存在"),
        "expected targeted NotFound guidance: {hint}"
    );
    // another error without recovery asks the person
    t.record("computer", r#"{"name":"E"}"#, Some("not found: E"), false);
    assert_eq!(t.verdict(), Some(Stuck::Ask("stuck_consecutive_errors")));
    // a successful call resets consecutive error tracking
    t.record("computer", r#"{"action":"key","key":"F2"}"#, None, false);
    assert_eq!(t.verdict(), None);
}

// FR-loop-9
#[test]
fn oscillating_between_two_calls_triggers_change_before_asking() {
    let mut t = Tracker::new(3);
    t.record("computer", r#"{"name":"Back"}"#, None, false);
    t.record("computer", r#"{"name":"Reload"}"#, None, false);
    t.record("computer", r#"{"name":"Back"}"#, None, false);
    assert_eq!(t.verdict(), None);
    t.record("computer", r#"{"name":"Reload"}"#, None, false);
    assert_eq!(t.verdict(), Some(Stuck::Change("stuck_oscillating")));
    assert_eq!(
        t.change_hint("stuck_oscillating"),
        crate::words::STUCK_OSCILLATING
    );
    // continuing the cycle asks the person
    t.record("computer", r#"{"name":"Back"}"#, None, false);
    assert_eq!(t.verdict(), Some(Stuck::Ask("stuck_oscillating")));
    // breaking out of the cycle resets
    t.record("shell", r#"{"cmd":"ls"}"#, None, false);
    assert_eq!(t.verdict(), None);
}

// INV-err-1
#[test]
fn repeated_permission_denials_nudge_early_and_stale_errors_guide_refresh() {
    let mut denied = Tracker::new(3);
    denied.record_gave(
        "edit_file",
        r#"{"path":"/etc/a"}"#,
        failed("denied a", ToolErrorKind::PermissionDenied),
        false,
    );
    denied.record_gave(
        "edit_file",
        r#"{"path":"/etc/b"}"#,
        failed("denied b", ToolErrorKind::PermissionDenied),
        false,
    );
    assert_eq!(denied.nudge(), Some(crate::words::NUDGE_PERMISSION_DENIED));

    let mut stale = Tracker::new(3);
    for i in 0..4 {
        stale.record_gave(
            "computer",
            &format!(r#"{{"id":{i}}}"#),
            failed("畫面變了", ToolErrorKind::StaleState),
            false,
        );
    }
    let hint = stale.change_hint("stuck_consecutive_errors");
    assert!(
        hint.contains("狀態已過期"),
        "expected StaleState recovery guidance: {hint}"
    );
}
