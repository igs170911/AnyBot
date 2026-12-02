//! edit_file beyond one exact place (#291): replace_all, CRLF files,
//! look-alike characters, and the lines around the change in the result.

use serde_json::json;

use super::rig::rig;

#[tokio::test]
async fn replace_all_changes_every_place_and_shows_them() {
    let r = rig("edit-all").await;
    r.write("a.txt", "x = 1\ny = 2\nx = 1\n");
    let o = r
        .call(
            "edit_file",
            json!({"path": "a.txt", "old_text": "x = 1", "new_text": "x = 9", "replace_all": "true"}),
        )
        .await;
    assert!(!o.is_error, "{}", o.text);
    assert!(o.text.contains("2 處"), "{}", o.text);
    assert!(
        o.text.contains("     1\tx = 9") && o.text.contains("     3\tx = 9"),
        "{}",
        o.text
    );
    assert_eq!(
        std::fs::read_to_string(r.path("a.txt")).unwrap(),
        "x = 9\ny = 2\nx = 9\n"
    );
}

#[tokio::test]
async fn the_result_shows_a_few_lines_around_the_change() {
    let r = rig("edit-around").await;
    let text: String = (1..=20).map(|n| format!("line {n}\n")).collect();
    r.write("a.txt", &text);
    let o = r
        .call(
            "edit_file",
            json!({"path": "a.txt", "old_text": "line 10\n", "new_text": "ten\n"}),
        )
        .await;
    assert!(!o.is_error, "{}", o.text);
    assert!(
        o.text.contains("     7\tline 7") && o.text.contains("    10\tten"),
        "{}",
        o.text
    );
    assert!(
        o.text.contains("    13\tline 13") && !o.text.contains("line 14"),
        "{}",
        o.text
    );
    assert!(!o.text.contains("line 6\n"), "{}", o.text);
}

#[tokio::test]
async fn a_crlf_file_is_matched_with_plain_line_ends_and_stays_crlf() {
    let r = rig("edit-crlf").await;
    r.write("w.txt", "one\r\ntwo\r\nthree\r\n");
    let o = r
        .call(
            "edit_file",
            json!({"path": "w.txt", "old_text": "one\ntwo", "new_text": "1\n2"}),
        )
        .await;
    assert!(!o.is_error, "{}", o.text);
    assert_eq!(
        std::fs::read_to_string(r.path("w.txt")).unwrap(),
        "1\r\n2\r\nthree\r\n"
    );
}

#[tokio::test]
async fn look_alike_characters_are_forgiven_only_when_one_place_fits() {
    let r = rig("edit-alike").await;
    r.write("q.md", "He said \u{201C}go\u{201D} \u{2014} now.\n");
    let o = r
        .call(
            "edit_file",
            json!({"path": "q.md", "old_text": "said \"go\" - now", "new_text": "said stop"}),
        )
        .await;
    assert!(!o.is_error, "{}", o.text);
    assert_eq!(
        std::fs::read_to_string(r.path("q.md")).unwrap(),
        "He said stop.\n"
    );
    r.write("two.md", "\u{2018}a\u{2019}\n\u{2018}a\u{2019}\n");
    let o = r
        .call(
            "edit_file",
            json!({"path": "two.md", "old_text": "'a'", "new_text": "b"}),
        )
        .await;
    assert!(o.is_error, "{}", o.text);
    assert_eq!(
        std::fs::read_to_string(r.path("two.md")).unwrap(),
        "\u{2018}a\u{2019}\n\u{2018}a\u{2019}\n"
    );
}
