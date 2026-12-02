//! Arguments the way models really send them, through the real tools.

use serde_json::json;

use super::rig::rig;

#[tokio::test]
async fn numbers_and_switches_written_as_text_are_taken() {
    let r = rig("lenient-read").await;
    r.write("a.txt", "one\ntwo\nthree\n");
    let out = r
        .call(
            "read_file",
            json!({"path": "a.txt", "offset": "2", "limit": "1"}),
        )
        .await;
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text.contains("two") && !out.text.contains("three"),
        "{}",
        out.text
    );
    let out = r
        .call(
            "shell",
            json!({"command": "echo hi", "interactive": "false", "timeout": "5"}),
        )
        .await;
    assert!(!out.is_error && out.text.contains("hi"), "{}", out.text);
}

#[tokio::test]
async fn a_wrong_field_is_named_before_anything_runs() {
    let r = rig("lenient-bad").await;
    r.write("a.txt", "one\n");
    let out = r
        .call("read_file", json!({"path": "a.txt", "offset": "first"}))
        .await;
    assert!(out.is_error);
    assert!(
        out.text.contains("offset") && out.text.contains("整數") && out.text.contains("\"first\""),
        "{}",
        out.text
    );
    let out = r
        .call("edit_file", json!({"old_text": "a", "new_text": "b"}))
        .await;
    assert!(out.is_error && out.text.contains("path"), "{}", out.text);
}
