//! Unit and invariant tests for capability bundles (`INV-cap-1`).

use super::*;

#[derive(Clone)]
struct OwnedRule {
    category: String,
    action: String,
    target: String,
    result: String,
    note: String,
    enabled: bool,
}

impl OwnedRule {
    fn snap(&self) -> RuleSnap<'_> {
        RuleSnap {
            category: &self.category,
            action: &self.action,
            target: &self.target,
            result: &self.result,
            note: &self.note,
            enabled: self.enabled,
        }
    }
}

fn baseline_rules() -> Vec<OwnedRule> {
    let mk = |result: &str, category: &str, action: &str, target: &str, note: &str| OwnedRule {
        category: category.into(),
        action: action.into(),
        target: target.into(),
        result: result.into(),
        note: note.into(),
        enabled: true,
    };
    vec![
        mk("block", "file", "*", "~/.ssh/**", "@private"),
        mk("block", "file", "*", "~/.local/share/anybot/**", "@datadir"),
        mk("block", "command", "run", "sudo", "@unrecoverable"),
        mk("ask", "file", "delete", "**", "@unrecoverable"),
        mk("ask", "browser", "click", "* text:付款|pay", "@payment"),
        mk("block", "screen", "operate", "* title:anybot", "@own_web"),
        mk("ask", "screen", "operate", "* text:付款|pay", "@payment"),
        mk("allow", "file", "read", "{workdir}/**", "@workdir"),
        mk("allow", "file", "write", "{workdir}/**", "@workdir"),
        mk("allow", "command", "run", "ls", "@readonly"),
        mk("allow", "browser", "open", "*", "@public_web"),
        mk("allow", "browser", "read", "*", "@public_web"),
        mk("allow", "browser", "click", "*", "@public_web"),
        mk("allow", "browser", "type", "*", "@public_web"),
        mk("allow", "screen", "look", "*", "@screen_look"),
        // User-added custom rule that must survive bundle changes.
        mk("allow", "file", "read", "/docs/**", "custom"),
    ]
}

fn apply_sim(rules: &mut Vec<OwnedRule>, plan: &CapabilityPlan) {
    rules.retain(|r| {
        !(r.result == "allow"
            && plan.categories.contains(&r.category.as_str())
            && plan.replace_notes.contains(&r.note.as_str()))
    });
    if let Some(disable) = plan.disable_wild_delete_ask {
        for r in rules.iter_mut() {
            if is_wild_delete_ask(&r.snap()) {
                r.enabled = !disable;
            }
        }
    }
    for m in &plan.rules {
        rules.push(OwnedRule {
            category: m.category.into(),
            action: m.action.into(),
            target: m.target.into(),
            result: m.result.into(),
            note: m.note.into(),
            enabled: true,
        });
    }
}

// INV-cap-1
#[test]
fn every_capability_level_round_trips_aligned_and_preserves_red_lines() {
    for id in CapabilityId::ALL {
        assert_eq!(CapabilityId::parse(id.as_str()), Some(id));
        for &level in id.levels() {
            assert_eq!(CapabilityLevel::parse(level.as_str()), Some(level));
            let plan = plan_for(id, level).expect("valid level builds a plan");
            let mut rules = baseline_rules();
            apply_sim(&mut rules, &plan);
            let snaps: Vec<RuleSnap<'_>> = rules.iter().map(OwnedRule::snap).collect();
            let state = inspect(id, plan.tool_enabled, &snaps);
            assert_eq!(state.level, level, "{id:?} {level:?}");
            assert!(state.aligned, "{id:?} {level:?}: {:?}", state.mismatch);
            assert_eq!(state.mismatch, None);
            if level == CapabilityLevel::Off {
                assert!(!plan.tool_enabled);
                assert!(plan.rules.is_empty());
            }
            // Hard red-lines and user custom rules are never removed.
            assert!(rules.iter().any(|r| r.note == "@private" && r.enabled));
            assert!(rules.iter().any(|r| r.note == "@datadir" && r.enabled));
            assert!(rules.iter().any(|r| r.note == "@own_web" && r.enabled));
            assert!(rules.iter().any(|r| r.note == "@payment" && r.enabled));
            assert!(rules.iter().any(|r| r.note == "custom" && r.enabled));
            // Every emitted rule passes core rule validation.
            for m in &plan.rules {
                assert_eq!(
                    crate::check_rule(m.category, m.action, m.target, "*", m.result),
                    Ok(())
                );
            }
        }
    }
}

#[test]
fn invalid_capability_level_pairs_are_refused() {
    assert!(plan_for(CapabilityId::Files, CapabilityLevel::Interact).is_none());
    assert!(plan_for(CapabilityId::Browser, CapabilityLevel::Develop).is_none());
    assert!(plan_for(CapabilityId::Screen, CapabilityLevel::Read).is_none());
    assert!(plan_for(CapabilityId::Manage, CapabilityLevel::Workspace).is_none());
}
