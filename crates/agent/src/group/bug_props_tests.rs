//! Property tests for the fixed group-chat bugs (#689).

use super::{handoff_line, mentions};
use proptest::prelude::*;

fn members() -> Vec<(i64, String)> {
    vec![
        (1, "甲".to_owned()),
        (2, "乙".to_owned()),
        (3, "丙".to_owned()),
    ]
}

proptest! {
    // bug: 80667cf6
    #[test]
    fn an_at_anywhere_but_the_last_line_is_never_a_hand_off(
        before in "[a-z @甲乙丙\n]{0,30}",
        last in "[a-z 甲乙丙]{1,20}",
    ) {
        // `last` has no '@' and does not start with one: whatever `before` says, nothing is handed over
        let text = format!("{before}\n@甲 hello\n{last}");
        prop_assume!(!last.trim().is_empty());
        prop_assert_eq!(handoff_line(&text), "");
        prop_assert!(mentions(handoff_line(&text), &members()).is_empty());
    }

    // bug: 80667cf6
    #[test]
    fn a_last_line_that_starts_with_at_hands_over_to_the_named_member(
        body in "[a-z 甲乙丙@\n]{0,40}",
        pick in 0usize..3,
        task in "[a-z ]{0,12}",
        trailing_blank in "[ \n]{0,4}",
    ) {
        let (id, name) = members()[pick].clone();
        let text = format!("{body}\n@{name} {task}{trailing_blank}");
        let got = mentions(handoff_line(&text), &members());
        prop_assert_eq!(got, vec![id]);
    }
}
