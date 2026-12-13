//! Unit tests for the argument helpers of the actions.

use serde_json::json;

use super::{Snapshot, arg, int, num};

// INV-tool-5
#[test]
fn a_step_that_left_the_page_as_it_was_moved_nothing() {
    let before = Snapshot::parse(&json!(["https://a", "T", "一\n二"]));
    let same = Snapshot::parse(&json!(["https://a", "T", "一\n二"]));
    assert!(!same.moved_since(&before));
    assert!(Snapshot::parse(&json!(["https://a", "T", "一\n二\n三"])).moved_since(&before));
    assert!(Snapshot::parse(&json!(["https://b", "T", "一\n二"])).moved_since(&before));
    assert!(Snapshot::parse(&json!(["https://a", "U", "一\n二"])).moved_since(&before));
    assert!(
        Snapshot::parse(&json!(["https://a", "T", "一"])).moved_since(&before),
        "a line that went away is a change too"
    );
}

#[test]
fn arguments_are_read_by_type_and_empty_text_counts_as_missing() {
    let a = json!({ "s": "x", "e": "", "n": 2.5, "i": 3 });
    assert_eq!(arg(&a, "s"), Some("x"));
    assert_eq!(arg(&a, "e"), None);
    assert_eq!(arg(&a, "none"), None);
    assert_eq!(num(&a, "n"), Some(2.5));
    assert_eq!(int(&a, "i"), Some(3));
    assert_eq!(int(&a, "n"), None);
}
