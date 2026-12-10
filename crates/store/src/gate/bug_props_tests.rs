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

const HARMLESS: &str = include_str!("../../migrations/0029_harmless_tools.sql");
const BROWSER: &str = include_str!("../../migrations/0035_browser_click_type.sql");
const NEW_TOOLS: [&str; 3] = ["work_notes", "ask_user", "activity_search"];

/// What an older Bot's rules looked like: kept as made, lacking the new rules, or without its harmless rule.
#[derive(Debug, Clone, Copy)]
enum Age {
    Current,
    Older,
    NoHarmless,
}

fn count(rules: &[crate::GateRule], f: impl Fn(&crate::GateRule) -> bool) -> usize {
    rules.iter().filter(|r| f(r)).count()
}

// bug: 728e89cd, 413eebba
#[test]
fn the_backfill_migrations_complete_older_bots_once_and_leave_the_rest_alone() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let n = std::cell::Cell::new(0u32);
    let age = prop_oneof![Just(Age::Current), Just(Age::Older), Just(Age::NoHarmless)];
    proptest!(ProptestConfig::with_cases(10), |(
        ages in proptest::collection::vec(age, 1..4),
        times in 1usize..3,
    )| {
        n.set(n.get() + 1);
        let db = Db::open(&temp_dir(&format!("gate-backfill-prop{}", n.get()))).unwrap();
        rt.block_on(async {
            for (i, a) in ages.iter().enumerate() {
                let bot = 10 + i64::try_from(i).unwrap();
                for r in db.gate_rules(bot).await.unwrap() {
                    let new_tool = NEW_TOOLS.contains(&r.target.as_str());
                    let browser = r.category == "browser" && ["click", "type"].contains(&r.action.as_str()) && r.result == "allow";
                    let drop_it = match a {
                        Age::Current => false,
                        Age::Older => new_tool || browser,
                        Age::NoHarmless => r.note == "@harmless" || browser,
                    };
                    if drop_it {
                        db.gate_delete_rule(r.id).await.unwrap();
                    }
                }
            }
            let mut before = Vec::new();
            for i in 0..ages.len() {
                before.push(db.gate_rules(10 + i64::try_from(i).unwrap()).await.unwrap().len());
            }
            for _ in 0..times {
                db.write(|c| Ok(c.execute_batch(HARMLESS)?)).await.unwrap();
                db.write(|c| Ok(c.execute_batch(BROWSER)?)).await.unwrap();
            }
            for (i, a) in ages.iter().enumerate() {
                let rules = db.gate_rules(10 + i64::try_from(i).unwrap()).await.unwrap();
                for t in NEW_TOOLS {
                    let got = count(&rules, |r| r.category == "tool" && r.target == t);
                    let want = if matches!(a, Age::NoHarmless) { 0 } else { 1 };
                    prop_assert_eq!(got, want, "{:?} {}", a, t);
                }
                for act in ["click", "type"] {
                    let got = count(&rules, |r| r.category == "browser" && r.action == act && r.target == "*" && r.result == "allow");
                    prop_assert_eq!(got, 1, "{:?} browser {}", a, act);
                }
                if matches!(a, Age::Current) {
                    prop_assert_eq!(rules.len(), before[i], "a complete Bot gets nothing twice");
                }
            }
            Ok(())
        })?;
    });
}
