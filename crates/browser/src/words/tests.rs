//! Unit tests for the words the model reads.

use super::*;

#[test]
fn messages_carry_their_arguments() {
    assert!(bad_action("fly").contains("fly"));
    assert!(opened("http://a/", "T").contains("http://a/"));
    assert!(tab_line(2, true, "http://a/", "T").contains("http://a/"));
    assert!(value_is("v").contains('v'));
    assert!(more_elements(7).contains('7'));
}

// #550: ask the person only for what only they can do, once per site; their hand-back goes on by itself
#[test]
fn the_login_note_asks_only_once_and_only_for_what_needs_the_person() {
    for must in [
        "不要停下來問",
        "同一個網站只問一次",
        "付款確認",
        "自動接著做",
        "設定檔",
        "自己的電腦",
    ] {
        assert!(NOTE_LOGIN.contains(must), "{must}");
    }
}
