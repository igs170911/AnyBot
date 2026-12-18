//! The beginning of an argument object, for any object and any cut of it.

use proptest::prelude::*;
use serde_json::{Value, json};

use super::*;

fn scalar() -> impl Strategy<Value = Value> {
    prop_oneof![
        any::<i32>().prop_map(|n| json!(n)),
        "[a-z]{0,4}".prop_map(|s| json!(s)),
        any::<bool>().prop_map(|b| json!(b)),
    ]
}

fn args() -> impl Strategy<Value = serde_json::Map<String, Value>> {
    let item = prop::collection::btree_map("[a-z]{1,3}", scalar(), 0..3)
        .prop_map(|m| Value::Object(m.into_iter().collect()));
    let value = prop_oneof![
        scalar(),
        prop::collection::vec(item, 0..6).prop_map(Value::Array)
    ];
    prop::collection::btree_map("[a-z]{1,3}", value, 0..5).prop_map(|m| m.into_iter().collect())
}

proptest! {
    // INV-early-2
    #[test]
    fn a_call_cut_after_some_members_and_some_items_is_the_beginning_of_the_whole(
        whole in args(),
        keep in 0usize..6,
        items in 0usize..6,
    ) {
        let cut: serde_json::Map<String, Value> = whole
            .iter()
            .take(keep)
            .map(|(k, v)| {
                let v = match v {
                    Value::Array(a) => Value::Array(a.iter().take(items).cloned().collect()),
                    other => other.clone(),
                };
                (k.clone(), v)
            })
            .collect();
        let (cut, whole) = (Value::Object(cut), Value::Object(whole));
        prop_assert!(starts_with_args(&cut, &whole));
        prop_assert!(may_be_same(&whole, &cut));
    }

    #[test]
    fn a_different_value_is_no_beginning(a in scalar(), b in scalar()) {
        prop_assume!(a != b);
        let (x, y) = (json!({"k": a}), json!({"k": b}));
        prop_assert!(!starts_with_args(&x, &y));
    }
}

#[test]
fn another_first_item_or_a_missing_member_is_no_beginning() {
    let whole = json!({"action": "batch", "steps": [{"a": 1}, {"a": 2}]});
    assert!(starts_with_args(&json!({"action": "batch"}), &whole));
    assert!(starts_with_args(&json!({"steps": [{"a": 1}]}), &whole));
    assert!(!starts_with_args(&json!({"steps": [{"a": 2}]}), &whole));
    assert!(!starts_with_args(
        &json!({"steps": [{"a": 1}, {"a": 2}, {"a": 3}]}),
        &whole
    ));
    assert!(!starts_with_args(&json!({"machine": "x"}), &whole));
}
