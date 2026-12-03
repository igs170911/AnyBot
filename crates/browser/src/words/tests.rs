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
