//! Property tests for the fixed rule-cleanup bugs (#689).

use crate::test_support::temp_dir;
use crate::{Db, Hook, NewGateRule};
use proptest::prelude::*;

fn rule(target: &str, note: &str) -> NewGateRule {
    NewGateRule {
        category: "command".into(),
        action: "run".into(),
        target: target.into(),
        machine: "*".into(),
        result: "allow".into(),
        note: note.into(),
        enabled: true,
        hook: Hook::default(),
    }
}

fn note() -> impl Strategy<Value = &'static str> {
    prop_oneof![
        Just("skill-trust:a"),
        Just("skill-tools:a"),
        Just("skill-trust:b"),
        Just("skill-tools:b"),
        Just("mine"),
        Just(""),
    ]
}

// bug: 3047037a
#[test]
fn forgetting_a_skill_removes_its_rules_everywhere_and_nothing_else() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let n = std::cell::Cell::new(0u32);
    proptest!(ProptestConfig::with_cases(16), |(rules in proptest::collection::vec((0i64..4, note()), 0..14))| {
        n.set(n.get() + 1);
        let db = Db::open(&temp_dir(&format!("gate-noted-prop{}", n.get()))).unwrap();
        rt.block_on(async {
            for (i, (bot, note)) in rules.iter().enumerate() {
                db.gate_add_rule(*bot, rule(&format!("/p{i}/**"), note)).await.unwrap();
            }
            let mut before = Vec::new();
            for bot in 0..4 {
                for r in db.gate_all_rules(bot).await.unwrap() {
                    before.push((bot, r.target, r.note));
                }
            }
            let gone = db
                .gate_delete_noted(vec!["skill-trust:a".into(), "skill-tools:a".into()])
                .await
                .unwrap();
            let mut after = Vec::new();
            for bot in 0..4 {
                for r in db.gate_all_rules(bot).await.unwrap() {
                    after.push((bot, r.target, r.note));
                }
            }
            let hit = |n: &str| n == "skill-trust:a" || n == "skill-tools:a";
            let want: Vec<_> = before.iter().filter(|(_, _, n)| !hit(n)).cloned().collect();
            prop_assert_eq!(&after, &want);
            prop_assert_eq!(gone, before.len() - want.len());
            Ok(())
        })?;
    });
}
