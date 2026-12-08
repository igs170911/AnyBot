//! The `anybot` tool at the gate: reading and changing are free, loosening
//! is asked in every mode.

use std::path::Path;

use anybot_core::Mode;
use serde_json::{Value, json};

use super::extract::Where;
use super::judge::{Call, Judgement, Why, judge_call};
use super::matcher::{Base, Outcome};

fn run(mode: Mode, args: &Value) -> Judgement {
    let (home, work) = (Path::new("/h/u"), Path::new("/h/u/w"));
    let call = Call {
        tool: "anybot",
        category: Some("manage"),
        args,
    };
    let at = Where {
        home,
        work,
        own: Path::new("/h/u/.anybot"),
    };
    judge_call(mode, &[], &call, &at, &Base { home, work })
}

fn all_allow() -> Value {
    json!({"method": "PUT", "path": "/settings/bot.permission_mode?bot=2", "body": {"value": "allow_all"}})
}

#[test]
fn loosening_is_asked_even_in_allow_all() {
    for mode in [Mode::AllowAll, Mode::Rules, Mode::AskAll] {
        let j = run(mode, &all_allow());
        assert_eq!(j.outcome, Outcome::Ask, "{mode:?}");
    }
    assert_eq!(run(Mode::AllowAll, &all_allow()).why, Why::Loosen);
    assert_eq!(Why::Loosen.code(), "loosen");
}

#[test]
fn reading_and_changing_are_allowed_in_rules_mode() {
    let read = json!({"method": "GET", "path": "/api/bots"});
    let change = json!({"method": "PUT", "path": "/bots/2", "body": {"instructions": "x"}});
    for args in [read, change] {
        assert_eq!(run(Mode::Rules, &args).outcome, Outcome::Allow, "{args}");
        assert_eq!(run(Mode::AllowAll, &args).outcome, Outcome::Allow);
        assert_eq!(run(Mode::AskAll, &args).outcome, Outcome::Ask);
    }
}

#[test]
fn an_explicit_rule_still_wins_for_a_change() {
    let (home, work) = (Path::new("/h/u"), Path::new("/h/u/w"));
    let args = json!({"method": "DELETE", "path": "/bots/2"});
    let call = Call {
        tool: "anybot",
        category: Some("manage"),
        args: &args,
    };
    let at = Where {
        home,
        work,
        own: Path::new("/h/u/.anybot"),
    };
    let rule = anybot_store::GateRule {
        id: 7,
        bot_id: 1,
        category: "anybot".into(),
        action: "change".into(),
        target: "/bots/*".into(),
        machine: "*".into(),
        result: "ask".into(),
        note: String::new(),
        enabled: true,
        hits: 0,
        last_hit_ms: None,
        hook: Default::default(),
    };
    let j = judge_call(Mode::Rules, &[rule], &call, &at, &Base { home, work });
    assert_eq!((j.outcome, j.rule), (Outcome::Ask, Some(7)));
}

#[test]
fn a_rule_that_allows_cannot_skip_the_card_for_a_loosen() {
    let (home, work) = (Path::new("/h/u"), Path::new("/h/u/w"));
    let args = all_allow();
    let call = Call {
        tool: "anybot",
        category: Some("manage"),
        args: &args,
    };
    let at = Where {
        home,
        work,
        own: Path::new("/h/u/.anybot"),
    };
    let rule = anybot_store::GateRule {
        id: 8,
        bot_id: 1,
        category: "anybot".into(),
        action: "*".into(),
        target: "*".into(),
        machine: "*".into(),
        result: "allow".into(),
        note: String::new(),
        enabled: true,
        hits: 0,
        last_hit_ms: None,
        hook: Default::default(),
    };
    for mode in [Mode::Rules, Mode::AllowAll] {
        let j = judge_call(
            mode,
            std::slice::from_ref(&rule),
            &call,
            &at,
            &Base { home, work },
        );
        assert_eq!((j.outcome, j.why), (Outcome::Ask, Why::Loosen), "{mode:?}");
    }
}
