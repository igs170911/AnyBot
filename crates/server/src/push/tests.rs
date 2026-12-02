//! Small pure pieces of the push module.

use super::*;

#[test]
fn only_https_or_this_machine_is_a_push_endpoint() {
    assert!(valid_endpoint("https://fcm.googleapis.com/fcm/send/x"));
    assert!(valid_endpoint("http://127.0.0.1:9/x"));
    assert!(!valid_endpoint("http://example.com/x"));
    assert!(!valid_endpoint("ftp://example.com"));
    assert!(!valid_endpoint("nothing"));
}

#[test]
fn presence_expires_and_matches_the_thread() {
    let p = Presence::default();
    p.report("d", Some(4));
    assert!(p.watching("d", 4));
    assert!(!p.watching("d", 5));
    assert!(!p.watching("other", 4));
    p.report("d", None);
    assert!(!p.watching("d", 4));
}
