//! Unit tests for stuck detection and structured error recovery hints.

use anybot_core::tool_error::ToolErrorKind;

use super::{Stuck, Tracker};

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
    denied.record_classified(
        "edit_file",
        r#"{"path":"/etc/a"}"#,
        Some("denied a"),
        Some(ToolErrorKind::PermissionDenied),
        false,
    );
    denied.record_classified(
        "edit_file",
        r#"{"path":"/etc/b"}"#,
        Some("denied b"),
        Some(ToolErrorKind::PermissionDenied),
        false,
    );
    assert_eq!(denied.nudge(), Some(crate::words::NUDGE_PERMISSION_DENIED));

    let mut stale = Tracker::new(3);
    for i in 0..4 {
        stale.record_classified(
            "computer",
            &format!(r#"{{"id":{i}}}"#),
            Some("畫面變了"),
            Some(ToolErrorKind::StaleState),
            false,
        );
    }
    let hint = stale.change_hint("stuck_consecutive_errors");
    assert!(
        hint.contains("狀態已過期"),
        "expected StaleState recovery guidance: {hint}"
    );
}
