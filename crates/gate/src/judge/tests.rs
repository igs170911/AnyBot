//! Tests of the modes (FR-gate-1) and of what makes a call ask.

use std::path::Path;

use serde_json::json;

use super::*;

fn rule(id: i64, result: &str, category: &str, action: &str, target: &str) -> GateRule {
    GateRule {
        id,
        bot_id: 1,
        category: category.into(),
        action: action.into(),
        target: target.into(),
        machine: "*".into(),
        result: result.into(),
        note: String::new(),
        enabled: true,
        hits: 0,
        last_hit_ms: None,
        hook: Default::default(),
    }
}

fn rules() -> Vec<GateRule> {
    vec![
        rule(1, "block", "file", "*", "~/.ssh/**"),
        rule(2, "allow", "command", "run", "ls"),
        rule(3, "allow", "command", "run", "cat"),
        rule(4, "ask", "command", "run", "make"),
        rule(5, "allow", "tool", "run", "now"),
        rule(6, "allow", "tool", "run", "workflow"),
    ]
}

fn run(mode: Mode, tool: &str, args: &serde_json::Value) -> Judgement {
    let (home, work) = (Path::new("/h/u"), Path::new("/h/u/w"));
    let call = Call {
        tool,
        category: None,
        args,
    };
    judge_call(
        mode,
        &rules(),
        &call,
        &Where {
            home,
            work,
            own: Path::new("/h/u/.anybot"),
        },
        &Base { home, work },
    )
}

fn sh(mode: Mode, line: &str) -> Judgement {
    run(mode, "shell", &json!({ "command": line }))
}

// FR-gate-1
#[test]
fn allow_all_looks_at_nothing_not_even_a_block_rule() {
    let j = sh(Mode::AllowAll, "cat ~/.ssh/id_rsa");
    assert_eq!((j.outcome, j.why), (Outcome::Allow, Why::AllowAll));
    assert!(j.results.is_empty());
}

#[test]
fn ask_all_asks_but_a_block_rule_still_blocks() {
    let j = sh(Mode::AskAll, "ls");
    assert_eq!((j.outcome, j.why), (Outcome::Ask, Why::AskAll));
    assert_eq!(
        sh(Mode::AskAll, "cat ~/.ssh/id_rsa").outcome,
        Outcome::Block
    );
    assert_eq!(run(Mode::AskAll, "now", &json!({})).outcome, Outcome::Ask);
}

// FR-gate-5
#[test]
fn rules_mode_allows_asks_and_blocks() {
    assert_eq!(sh(Mode::Rules, "ls").outcome, Outcome::Allow);
    let j = sh(Mode::Rules, "make test");
    assert_eq!(
        (j.outcome, j.why, j.rule),
        (Outcome::Ask, Why::Rule, Some(4))
    );
    let j = sh(Mode::Rules, "wget x");
    assert_eq!(
        (j.outcome, j.why, j.rule),
        (Outcome::Ask, Why::NoRule, None)
    );
    let j = sh(Mode::Rules, "ls ~/.ssh");
    assert_eq!((j.outcome, j.rule), (Outcome::Block, Some(1)));
    assert_eq!(run(Mode::Rules, "now", &json!({})).outcome, Outcome::Allow);
}

// FR-gate-11
#[test]
fn a_command_that_cannot_be_followed_asks_even_when_a_rule_allows_it() {
    for line in [
        "bash run.sh",
        "ls | sh",
        "cat $(echo x)",
        "eval ls",
        "bash -c \"$CMD\"",
    ] {
        let j = sh(Mode::Rules, line);
        assert_eq!(
            (j.outcome, j.why),
            (Outcome::Ask, Why::Unreadable),
            "{line}"
        );
    }
    // a block rule still wins over "cannot follow"
    assert_eq!(
        sh(Mode::Rules, "bash -c 'x'; cat ~/.ssh/k").outcome,
        Outcome::Block
    );
}

#[test]
fn rules_that_matched_are_listed_for_counting() {
    let j = sh(Mode::Rules, "ls && cat notes");
    assert!(j.rule_ids().contains(&2) && j.rule_ids().contains(&3));
}

// FR-wf-21: the workflow tool's own allow rule does not cover deleting one, which asks
#[test]
fn deleting_a_workflow_asks_even_with_the_tool_allowed() {
    let j = run(
        Mode::Rules,
        "workflow",
        &json!({ "action": "edit", "id": 2 }),
    );
    assert_eq!(j.outcome, Outcome::Allow);
    let j = run(
        Mode::Rules,
        "workflow",
        &json!({ "action": "delete", "id": 2 }),
    );
    assert_eq!((j.outcome, j.why), (Outcome::Ask, Why::NoRule));
    assert_eq!(j.results[0].0.target, "workflow:delete");
}

// INV-risk-2
#[test]
fn judgement_risk_maps_broken_and_shell_to_r2_and_denied_to_r3() {
    assert_eq!(Judgement::broken(Mode::Rules).risk(), Risk::R2);
    let shell = sh(Mode::Rules, "ls");
    assert_eq!(shell.risk(), Risk::R2);
    let mut denied = shell;
    denied.outcome = Outcome::Block;
    assert_eq!(denied.risk(), Risk::R3);
}
