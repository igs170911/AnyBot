//! The scan of a tool call's arguments as they arrive, against cuts in every place.

use proptest::prelude::*;
use serde_json::{Map, Value, json};

use super::*;

fn ws() -> impl Strategy<Value = String> {
    proptest::collection::vec(
        prop_oneof![Just(' '), Just('\n'), Just('\t'), Just('\r')],
        0..3,
    )
    .prop_map(|v| v.into_iter().collect())
}

/// Strings with what a scanner could trip on: braces, quotes, backslashes, multi-byte characters.
fn text() -> impl Strategy<Value = String> {
    proptest::collection::vec(
        prop_oneof![
            Just("{".to_owned()),
            Just("}".to_owned()),
            Just("[".to_owned()),
            Just("]".to_owned()),
            Just("\"".to_owned()),
            Just("\\".to_owned()),
            Just(",".to_owned()),
            Just("中文".to_owned()),
            Just("\u{1F600}".to_owned()),
            "[a-z0-9 ]{0,4}",
        ],
        0..6,
    )
    .prop_map(|v| v.concat())
}

fn scalar() -> impl Strategy<Value = Value> {
    prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::from),
        any::<i32>().prop_map(Value::from),
        (-1000i32..1000).prop_map(|n| Value::from(f64::from(n) / 8.0)),
        text().prop_map(Value::from),
    ]
}

fn value() -> impl Strategy<Value = Value> {
    scalar().prop_recursive(2, 8, 3, |inner| {
        prop_oneof![
            proptest::collection::vec(inner.clone(), 0..3).prop_map(Value::from),
            proptest::collection::btree_map("[a-c]{1,2}", inner, 0..3)
                .prop_map(|m| Value::Object(m.into_iter().collect())),
        ]
    })
}

fn object() -> impl Strategy<Value = Value> {
    proptest::collection::btree_map(text(), value(), 0..4)
        .prop_map(|m| Value::Object(m.into_iter().collect()))
}

/// A whole argument text, what it holds before and after the array, and the array.
#[derive(Debug, Clone)]
struct Doc {
    text: String,
    head: Map<String, Value>,
    items: Vec<Value>,
}

fn doc() -> impl Strategy<Value = Doc> {
    let members = || proptest::collection::btree_map("[a-z]{1,4}", value(), 0..3);
    let items = proptest::collection::vec(object(), 0..4);
    let space = proptest::collection::vec(ws(), 24);
    (members(), members(), items, space).prop_map(|(pre, post, items, sp)| {
        let mut sp = sp.into_iter();
        let mut w = || sp.next().unwrap_or_default();
        let mut text = format!("{}{{{}", w(), w());
        let member = |k: &str, v: &str, w: &mut dyn FnMut() -> String| {
            format!("{}{}{}:{}{}", json!(k), w(), "", w(), v)
        };
        let mut first = true;
        for (k, v) in &pre {
            if !first {
                text += &format!("{},{}", w(), w());
            }
            first = false;
            text += &member(k, &v.to_string(), &mut w);
        }
        if !first {
            text += &format!("{},{}", w(), w());
        }
        text += &format!("\"steps\"{}:{}[{}", w(), w(), w());
        let joined: Vec<String> = items.iter().map(Value::to_string).collect();
        for (i, it) in joined.iter().enumerate() {
            if i > 0 {
                text += &format!("{},{}", w(), w());
            }
            text += it;
        }
        text += &format!("{}]", w());
        for (k, v) in &post {
            text += &format!("{},{}", w(), w());
            text += &member(k, &v.to_string(), &mut w);
        }
        text += &format!("{}}}{}", w(), w());
        Doc {
            text,
            head: pre.into_iter().collect(),
            items,
        }
    })
}

/// Feed `bytes` cut after each of `cuts` (any order); what came out after every piece.
fn feed(bytes: &[u8], cuts: &[usize]) -> (ItemScan, Vec<Vec<Value>>) {
    let mut at: Vec<usize> = cuts.iter().map(|c| c % (bytes.len() + 1)).collect();
    at.push(bytes.len());
    at.sort_unstable();
    let mut scan = ItemScan::new("steps");
    let mut out = vec![];
    let mut from = 0;
    for to in at {
        out.push(scan.push_bytes(&bytes[from..to]));
        from = to;
    }
    (scan, out)
}

fn flat(rounds: &[Vec<Value>]) -> Vec<Value> {
    rounds.iter().flatten().cloned().collect()
}

proptest! {
    // INV-early-1
    #[test]
    fn pieces_only_ever_add_finished_elements_of_the_final_array(
        d in doc(),
        cuts in proptest::collection::vec(any::<usize>(), 0..12),
    ) {
        let want = serde_json::from_str::<Value>(&d.text).unwrap()["steps"].clone();
        let want = want.as_array().unwrap().clone();
        let bytes = d.text.as_bytes();
        let mut all = vec![];
        let (scan, rounds) = feed(bytes, &cuts);
        for r in &rounds {
            all.extend(r.iter().cloned());
            prop_assert!(all.len() <= want.len());
            prop_assert_eq!(&all[..], &want[..all.len()]);
        }
        prop_assert_eq!(&all, &d.items);
        prop_assert_eq!(scan.head(), &d.head);
        prop_assert!(!scan.failed());
        prop_assert!(scan.closed());
    }

    // INV-early-1
    #[test]
    fn any_cutting_gives_what_one_piece_gives(
        d in doc(),
        cuts in proptest::collection::vec(any::<usize>(), 0..12),
    ) {
        let (_, once) = feed(d.text.as_bytes(), &[]);
        let (_, cut) = feed(d.text.as_bytes(), &cuts);
        prop_assert_eq!(flat(&once), flat(&cut));
    }

    // INV-early-1
    #[test]
    fn a_text_cut_anywhere_gives_a_prefix_of_what_the_whole_gives(
        d in doc(),
        at in any::<usize>(),
        cuts in proptest::collection::vec(any::<usize>(), 0..6),
    ) {
        let bytes = d.text.as_bytes();
        let end = at % (bytes.len() + 1);
        let (_, whole) = feed(bytes, &[]);
        let (_, part) = feed(&bytes[..end], &cuts);
        let (whole, part) = (flat(&whole), flat(&part));
        prop_assert!(part.len() <= whole.len());
        prop_assert_eq!(&part[..], &whole[..part.len()]);
    }

    // INV-early-1
    #[test]
    fn any_bytes_never_break_the_scan(
        bytes in proptest::collection::vec(any::<u8>(), 0..200),
        cuts in proptest::collection::vec(any::<usize>(), 0..6),
    ) {
        let (_, once) = feed(&bytes, &[]);
        let (_, cut) = feed(&bytes, &cuts);
        prop_assert_eq!(flat(&once), flat(&cut));
    }
}

fn scan_all(text: &str) -> (ItemScan, Vec<Value>) {
    let mut scan = ItemScan::new("steps");
    let out = scan.push(text);
    (scan, out)
}

#[test]
fn an_element_that_is_not_finished_is_not_given() {
    let (_, out) = scan_all(r#"{"steps":[{"a":1},{"b":"x"#);
    assert_eq!(out, vec![json!({"a": 1})]);
}

#[test]
fn a_piece_that_ends_inside_a_character_waits_for_the_rest() {
    let text = r#"{"steps":[{"a":"中"}]}"#.as_bytes();
    let cut = text.iter().position(|&b| b == 0xE4).unwrap() + 1;
    let mut scan = ItemScan::new("steps");
    assert!(scan.push_bytes(&text[..cut]).is_empty());
    assert_eq!(scan.push_bytes(&text[cut..]), vec![json!({"a": "中"})]);
}

#[test]
fn the_head_and_what_follows_are_known_as_they_are_written() {
    let mut scan = ItemScan::new("steps");
    scan.push(r#"{"action":"batch","n":12"#);
    // a number may still grow: not taken until something follows it
    assert_eq!(scan.head().get("n"), None);
    scan.push(r#","steps":[{"x":1}"#);
    assert_eq!(scan.head().get("n"), Some(&json!(12)));
    assert_eq!(scan.head().get("action"), Some(&json!("batch")));
    assert_eq!(scan.after_first(), Follow::Unknown);
    assert_eq!(scan.more_members(), None);
    scan.push(r#" ,{"x":2}] ,"extra":1}"#);
    assert_eq!(scan.after_first(), Follow::Comma);
    assert_eq!(scan.more_members(), Some(true));
}

#[test]
fn the_first_element_followed_by_the_end_is_known() {
    let mut scan = ItemScan::new("steps");
    scan.push(r#"{"steps":[{"x":1}"#);
    assert_eq!(scan.after_first(), Follow::Unknown);
    scan.push(" ]}");
    assert_eq!(scan.after_first(), Follow::Close);
    assert_eq!(scan.more_members(), Some(false));
    assert!(scan.closed());
}

#[test]
fn an_element_that_is_not_an_object_closes_the_scan() {
    for text in [
        r#"{"steps":[1,{"a":1}]}"#,
        r#"{"steps":[{"a":1},"x",{"b":2}]}"#,
        r#"{"steps":[{"a":1},]}"#,
        r#"{"steps":{"a":1}}"#,
        r#"{"other":1}"#,
        "[1]",
    ] {
        let (scan, out) = scan_all(text);
        assert!(scan.failed(), "{text}");
        assert!(out.len() <= 1, "{text}");
        let mut scan = scan;
        assert!(scan.push(r#"{"a":1}"#).is_empty());
    }
}

#[test]
fn the_field_may_come_after_other_members_and_before_more() {
    let (scan, out) = scan_all(r#"{"a":[1,2],"b":{"c":"]"},"steps":[{"k":"}]"}],"z":0}"#);
    assert_eq!(out, vec![json!({"k": "}]"})]);
    assert_eq!(scan.head().len(), 2);
    assert_eq!(scan.more_members(), Some(true));
}
