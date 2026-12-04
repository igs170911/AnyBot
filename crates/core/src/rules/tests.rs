//! Tests of running rules over a text.

use super::*;

fn rule(id: i64, cond: &str, param: &str, how: &str, replace: &str) -> TextRule {
    TextRule {
        id,
        phase: "reply".into(),
        cond: cond.into(),
        param: param.into(),
        how: how.into(),
        replace: replace.into(),
        note: String::new(),
    }
}

const NONE: Ctx<'static> = Ctx {
    user: "",
    unverified: false,
};

// FR-rule-5
#[test]
fn fixes_run_in_order_and_twice_is_once() {
    let rules = vec![
        rule(1, "simplified", "*", "fix", ""),
        rule(2, "contains", "軟體", "fix", "software"),
    ];
    let once = apply(&rules, "reply", "这是软件", &NONE);
    assert_eq!(once.text, "這是software");
    assert_eq!(once.hits.iter().map(|h| h.rule).collect::<Vec<_>>(), [1, 2]);
    let twice = apply(&rules, "reply", &once.text, &NONE);
    assert_eq!(twice.text, once.text);
    assert!(twice.hits.is_empty());
}

// FR-rule-5, FR-rule-14
#[test]
fn the_strongest_finding_wins_and_a_fix_says_what_it_changed() {
    let rules = vec![
        rule(1, "emoji", "*", "flag", ""),
        rule(2, "contains", "bad", "ask", ""),
        rule(3, "length", "3", "retry", ""),
        rule(4, "contains", "x", "fix", "y"),
    ];
    let got = apply(&rules, "reply", "a bad 😀 x", &NONE);
    assert_eq!(got.retry, Some(3));
    assert_eq!(got.ask, Some(2));
    assert_eq!(got.flags, [1]);
    let fix = got.hits.iter().find(|h| h.rule == 4).unwrap();
    assert_eq!(fix.change, Some(("x".into(), "y".into())));
    assert_eq!(got.text, "a bad 😀 y");
}

// FR-rule-7
#[test]
fn a_rule_that_fails_keeps_the_text_and_is_named() {
    let rules = vec![
        rule(5, "pattern", "(", "fix", ""),
        rule(6, "contains", "a", "fix", "b"),
    ];
    let got = apply(&rules, "reply", "aaa", &NONE);
    assert_eq!(got.text, "bbb", "the others still run");
    assert_eq!(got.errors, [(5, "bad_pattern".to_owned())]);
}

#[test]
fn only_the_rules_of_the_moment_run() {
    let mut r = rule(1, "contains", "a", "fix", "b");
    r.phase = "after".into();
    assert_eq!(
        apply(std::slice::from_ref(&r), "reply", "a", &NONE).text,
        "a"
    );
    assert_eq!(apply(&[r], "after", "a", &NONE).text, "b");
}

#[test]
fn rules_are_checked_against_the_vocabulary() {
    assert!(check_text_rule("reply", "simplified", "*", "fix", "").is_ok());
    assert_eq!(
        check_text_rule("before", "emoji", "*", "flag", ""),
        Err("bad_phase")
    );
    assert_eq!(
        check_text_rule("reply", "nope", "*", "flag", ""),
        Err("bad_action")
    );
    assert_eq!(
        check_text_rule("reply", "length", "9", "fix", ""),
        Err("bad_how")
    );
    assert_eq!(
        check_text_rule("after", "emoji", "*", "retry", ""),
        Err("bad_how")
    );
    assert_eq!(
        check_text_rule("reply", "pattern", "(", "flag", ""),
        Err("bad_pattern")
    );
    assert_eq!(
        check_text_rule("reply", "length", "x", "flag", ""),
        Err("bad_target")
    );
}

// FR-rule-9
#[test]
fn a_case_passes_when_the_rule_catches_it() {
    let fix = rule(1, "simplified", "*", "fix", "");
    assert!(passes_case(&fix, "这是软件", &NONE));
    assert!(!passes_case(&fix, "這是軟體", &NONE));
    let flag = rule(2, "emoji", "*", "flag", "");
    assert!(passes_case(&flag, "ok 😀", &NONE));
}

// NFR-rule-1
#[test]
fn an_answer_goes_through_many_rules_in_a_few_milliseconds() {
    let mut rules = vec![rule(1, "simplified", "*", "fix", "")];
    for i in 2..30 {
        rules.push(rule(i, "contains", &format!("word{i}"), "flag", ""));
    }
    let text = "这是软件的说明。".repeat(60);
    apply(&rules, "reply", "这", &NONE); // the first use loads the dictionaries
    // the best of a few runs: another test running at the same moment must not fail this one
    let mut best = std::time::Duration::MAX;
    let mut got = Applied::default();
    for _ in 0..5 {
        let t = std::time::Instant::now();
        got = apply(&rules, "reply", &text, &NONE);
        best = best.min(t.elapsed());
    }
    // 5 ms is for the release build (about 1.5 ms there); a debug build is 15 times slower
    let limit = if cfg!(debug_assertions) { 100 } else { 5 };
    assert!(best < std::time::Duration::from_millis(limit), "{best:?}");
    assert!(!got.text.contains('软'));
}

// FR-rule-3
#[test]
fn asking_the_model_is_the_last_resort_and_never_decided_here() {
    assert!(check_text_rule("reply", "model", "sounds rude", "retry", "").is_ok());
    assert_eq!(
        check_text_rule("reply", "model", "x", "fix", ""),
        Err("bad_how")
    );
    assert_eq!(
        check_text_rule("after", "model", "x", "flag", ""),
        Err("bad_phase")
    );
    let rules = vec![rule(1, "model", "sounds rude", "retry", "")];
    let got = apply(&rules, "reply", "anything", &NONE);
    assert!(got.retry.is_none() && got.hits.is_empty());
    assert!(model_says_yes(" YES, it does"));
    assert!(!model_says_yes("No"));
    let (system, user) = model_question("sounds rude", "hello");
    assert!(system.contains("YES") && user.contains("sounds rude") && user.contains("hello"));
}
