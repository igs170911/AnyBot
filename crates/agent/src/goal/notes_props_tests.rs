//! Property tests of the rule that an open goal's notes keep its goal and criteria (INV-step-1).

use proptest::prelude::*;

use super::notes::lowered;

fn notes(goal: &str, criteria: &[String], ticked: bool) -> String {
    let mark = if ticked { "x" } else { " " };
    let mut lines = vec![format!("- [{mark}] 目標：{goal}")];
    lines.extend(criteria.iter().map(|c| format!("- [ ] 驗收：{c}")));
    lines.join("\n")
}

proptest! {
    // INV-step-1
    #[test]
    fn adding_lines_and_ticking_never_lower_an_open_goal(
        goal in "[a-z]{1,8}",
        criteria in prop::collection::vec("[a-z]{1,8}", 1..5),
        extra in "[a-z]{1,8}",
        ticked in any::<bool>(),
    ) {
        let before = notes(&goal, &criteria, false);
        let mut after = notes(&goal, &criteria, ticked);
        after.push_str(&format!("\n- [ ] 驗收：{extra}"));
        prop_assert!(lowered(&before, &after).is_empty(), "{after}");
    }

    // INV-step-1
    #[test]
    fn dropping_a_criterion_always_lowers_it(
        goal in "[a-z]{1,8}",
        criteria in prop::collection::hash_set("[a-z]{1,8}", 1..5),
    ) {
        let criteria: Vec<String> = criteria.into_iter().collect();
        let before = notes(&goal, &criteria, false);
        let after = notes(&goal, &criteria[1..], false);
        prop_assert_eq!(lowered(&before, &after), vec![criteria[0].clone()]);
    }
}
