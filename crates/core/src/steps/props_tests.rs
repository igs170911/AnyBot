//! Property tests of the step record (INV-step-3): a verify or deliver only ever follows an act on its target.

use proptest::prelude::*;

use super::{Kind, Ran, intent};

proptest! {
    // INV-step-3
    #[test]
    fn a_verify_depends_on_the_latest_act_of_its_target_and_nothing_else_does(
        calls in prop::collection::vec(
            (prop::sample::select(vec!["read_file", "edit_file", "send_file", "work_notes"]),
             prop::sample::select(vec!["a.txt", "b.txt"])),
            1..10,
        ),
    ) {
        let mut earlier: Vec<Ran> = Vec::new();
        for (i, (name, path)) in calls.iter().enumerate() {
            let args = serde_json::json!({ "path": path });
            let step = intent(name, &args, 0, &earlier);
            let latest_act = earlier
                .iter()
                .rev()
                .find(|r| r.kind == Kind::Act && r.target.as_deref() == Some(*path))
                .map(|r| r.id.clone());
            match step.kind {
                Kind::Verify | Kind::Deliver => {
                    prop_assert_eq!(step.depends_on.clone(), latest_act.iter().cloned().collect::<Vec<_>>());
                    prop_assert_eq!(step.evidence_refs.len(), latest_act.is_some() as usize);
                }
                Kind::Observe => prop_assert!(latest_act.is_none()),
                Kind::Act => prop_assert!(*name == "edit_file" || *name == "work_notes"),
            }
            earlier.push(Ran {
                id: format!("c{i}"),
                kind: step.kind,
                target: step.target,
                ended_at: Some(i as u64),
            });
        }
    }
}
