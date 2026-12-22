//! Property tests of the rule that an open goal's notes keep its goal and criteria (INV-step-1).

use proptest::prelude::*;

use super::notes::{approve_plan, goal, lowered, sheet, start_goal};
use crate::verify_words::VERIFIED_MARK;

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

    // INV-goal-1
    #[test]
    fn a_goal_set_by_the_person_is_the_only_goal_open_and_whole(
        had in "[a-z]{1,8}",
        ticked in any::<bool>(),
        words in prop::collection::vec("[^\\s]{1,8}", 1..5),
        gaps in prop::collection::vec("[ \t\r\n]{1,3}", 5),
        marks in 0usize..3,
    ) {
        let mut said = String::new();
        for (w, gap) in words.iter().zip(&gaps) {
            said.push_str(w);
            said.push_str(gap);
        }
        said.push_str(&VERIFIED_MARK.repeat(marks));
        let old = notes(&had, &["c".to_owned()], ticked);
        let now = start_goal(&old, &said).unwrap_or_else(|| old.clone());
        let g = goal(&now);
        prop_assert!(g.is_some(), "{now}");
        if let Some(g) = g {
            prop_assert!(!g.ticked && !g.verified, "{now}");
            prop_assert_eq!(g.text, words.join(" "));
        }
        prop_assert_eq!(now.matches("目標：").count(), 1);
        // said again it goes on: nothing written since is lost
        prop_assert_eq!(start_goal(&now, &said), None);
    }

    // INV-goal-1
    #[test]
    fn an_approved_plan_asks_for_its_own_criteria_only(
        old in prop::collection::hash_set("[a-m]{1,8}", 0..4),
        new in prop::collection::hash_set("[n-z]{1,8}", 1..4),
        ticked in any::<bool>(),
        plan_first in any::<bool>(),
    ) {
        let new: Vec<String> = new.into_iter().collect();
        let before = notes("old", &old.into_iter().collect::<Vec<_>>(), ticked);
        let plan = notes("new", &new, false).replace("目標：", "計畫目標：");
        let both = if plan_first { format!("{plan}\n{before}") } else { format!("{before}\n{plan}") };
        let got = approve_plan(&both, &before).unwrap_or_default();
        prop_assert_eq!(goal(&got).map(|g| (g.text, g.ticked)), Some(("new".to_owned(), false)));
        prop_assert_eq!(sheet(&got).criteria, new);
    }
}
