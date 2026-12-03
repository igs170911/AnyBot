//! Unit tests for the argument helpers of the actions.

use serde_json::json;

use super::{arg, int, num};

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
