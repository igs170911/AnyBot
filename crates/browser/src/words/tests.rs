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
