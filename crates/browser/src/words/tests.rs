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

#[test]
fn every_failure_names_what_went_wrong() {
    assert!(need("url").contains("url"));
    assert!(still_loading(12).contains("12"));
    assert!(no_such_profile("work").contains("work"));
    assert!(launch_failed("no display").contains("no display"));
    assert!(failed("socket closed").contains("socket closed"));
    assert!(is_disabled("Send").contains("Send"));
    assert!(no_such_file("a/b.txt").contains("a/b.txt"));
    assert!(download_failed("timeout").contains("timeout"));
    assert!(fetch_failed("dns").contains("dns"));
    assert!(no_such_secret(42).contains("42"));
    assert!(not_fillable("otp").contains("otp"));
    assert!(fill_refused("wrong site").contains("wrong site"));
    assert!(post_log_unreadable("locked").contains("locked"));
}

#[test]
fn how_long_ago_is_said_in_the_biggest_unit_that_fits() {
    let min = 60_000;
    assert_eq!(ago(0), "1 分鐘前");
    assert_eq!(ago(59 * min), "59 分鐘前");
    assert_eq!(ago(3 * 60 * min), "3 小時前");
    assert_eq!(ago(49 * 60 * min), "2 天前");
}

// #696: every web task, logins included, is done in the Bot's own browser by numbers
#[test]
fn the_browser_is_where_logins_and_forms_are_done() {
    for word in ["登入", "填表", "編號", "設定檔"] {
        assert!(BROWSER_DESC.contains(word), "{word}");
    }
    for text in [BROWSER_DESC, FETCH_DESC] {
        assert!(!text.contains("computer"), "{text}");
        assert!(!text.contains("使用者平常的瀏覽器"), "{text}");
    }
    assert!(FETCH_DESC.contains("browser"));
}

#[test]
fn a_blocked_sandbox_is_explained_with_the_way_out() {
    let text = crate::tool::model_text(&crate::error::Error::UsernsBlocked);
    assert!(text.contains("Chrome") && text.contains("沙盒") && text.contains("重試"));
}
