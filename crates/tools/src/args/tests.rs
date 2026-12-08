//! Unit tests for `args`.
use serde_json::json;

use super::coerce;

fn schema() -> serde_json::Value {
    json!({
        "type": "object",
        "properties": {
            "path": { "type": "string" },
            "replace_all": { "type": "boolean" },
            "offset": { "type": "integer" },
            "seconds": { "type": "number" },
            "env": { "type": "array", "items": { "type": "string" } },
            "action": { "type": "string", "enum": ["screen", "type", "stop"] },
            "edits": { "type": "array", "items": {
                "type": "object",
                "properties": { "old_text": { "type": "string" }, "line": { "type": "integer" } },
                "required": ["old_text"],
            } },
        },
        "required": ["path"],
    })
}

#[test]
fn what_models_often_send_is_taken() {
    let got = coerce(
        &schema(),
        json!({
            "path": "a.txt", "replace_all": "true", "offset": "12", "seconds": "1.5",
            "env": "TOKEN", "action": "Stop",
        }),
    )
    .unwrap();
    assert_eq!(
        got,
        json!({
            "path": "a.txt", "replace_all": true, "offset": 12, "seconds": 1.5,
            "env": ["TOKEN"], "action": "stop",
        })
    );
    let more = coerce(
        &schema(),
        json!({"path": 7, "replace_all": 1, "offset": 3.0, "env": "[\"A\",\"B\"]"}),
    )
    .unwrap();
    assert_eq!(
        more,
        json!({"path": "7", "replace_all": true, "offset": 3, "env": ["A", "B"]})
    );
    for (text, b) in [
        ("1", true),
        ("no", false),
        (" FALSE ", false),
        ("yes", true),
    ] {
        let v = coerce(&schema(), json!({"path": "a", "replace_all": text})).unwrap();
        assert_eq!(v["replace_all"], json!(b), "{text}");
    }
}

#[test]
fn the_whole_call_as_json_text_and_nulls_are_taken() {
    let got = coerce(&schema(), json!("{\"path\": \"a\", \"offset\": null}")).unwrap();
    assert_eq!(got, json!({"path": "a"}));
    let empty = json!({"type": "object", "properties": {}});
    assert_eq!(coerce(&empty, serde_json::Value::Null).unwrap(), json!({}));
}

#[test]
fn what_does_not_fit_names_the_field_what_it_wants_and_what_came() {
    let e = coerce(&schema(), json!({"path": "a", "offset": "ten"})).unwrap_err();
    assert!(
        e.contains("offset") && e.contains("整數") && e.contains("\"ten\""),
        "{e}"
    );
    let e = coerce(&schema(), json!({"path": "a", "replace_all": "maybe"})).unwrap_err();
    assert!(
        e.contains("replace_all") && e.contains("true 或 false"),
        "{e}"
    );
    let e = coerce(&schema(), json!({"path": "a", "offset": 2.5})).unwrap_err();
    assert!(e.contains("offset") && e.contains("2.5"), "{e}");
    let e = coerce(&schema(), json!({"path": "a", "action": "dance"})).unwrap_err();
    assert!(
        e.contains("action") && e.contains("screen、type、stop"),
        "{e}"
    );
    let e = coerce(&schema(), json!({"offset": 1})).unwrap_err();
    assert!(e.contains("path") && e.contains("文字"), "{e}");
    let e = coerce(&schema(), json!(["a"])).unwrap_err();
    assert!(e.contains("物件"), "{e}");
}

#[test]
fn a_nested_field_is_named_by_its_path() {
    let e = coerce(
        &schema(),
        json!({"path": "a", "edits": [{"old_text": "x"}, {"old_text": "y", "line": "z"}]}),
    )
    .unwrap_err();
    assert!(e.contains("edits[1].line"), "{e}");
    let e = coerce(&schema(), json!({"path": "a", "edits": [{"line": 1}]})).unwrap_err();
    assert!(e.contains("edits[0].old_text"), "{e}");
}

#[test]
fn a_long_value_is_cut_in_the_complaint() {
    let long = "x".repeat(500);
    let e = coerce(&schema(), json!({"path": "a", "offset": long})).unwrap_err();
    assert!(e.chars().count() < 250, "{e}");
}
