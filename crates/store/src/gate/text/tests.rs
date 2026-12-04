//! Tests of the rules about text in the rules table.

use crate::test_support::temp_dir;
use crate::{Db, Error, Hook, NewGateRule};

fn text_rule(cond: &str, target: &str, how: &str, cases: &[&str]) -> NewGateRule {
    NewGateRule {
        category: "text".into(),
        action: cond.into(),
        target: target.into(),
        machine: "*".into(),
        result: "allow".into(),
        note: String::new(),
        enabled: true,
        hook: Hook {
            phase: "reply".into(),
            how: how.into(),
            cases: cases.iter().map(|c| (*c).to_owned()).collect(),
            ..Hook::default()
        },
    }
}

// FR-rule-1, FR-rule-11
#[tokio::test]
async fn every_bot_has_the_traditional_chinese_rule_and_the_gate_does_not_see_it() {
    let db = Db::open(&temp_dir("text-builtin")).unwrap();
    for bot in [0, 7] {
        let text = db.gate_text_rules(bot).await.unwrap();
        assert_eq!(text.len(), 1);
        let r = &text[0];
        assert_eq!(
            (
                r.action.as_str(),
                r.hook.phase.as_str(),
                r.hook.how.as_str()
            ),
            ("simplified", "reply", "fix")
        );
        assert_eq!(r.note, "@traditional");
        assert!(
            db.gate_rules(bot)
                .await
                .unwrap()
                .iter()
                .all(|r| !r.hook.is_text())
        );
        let all = db.gate_all_rules(bot).await.unwrap();
        assert_eq!(all.len(), db.gate_rules(bot).await.unwrap().len() + 1);
    }
}

// FR-rule-9
#[tokio::test]
async fn a_rule_must_catch_its_cases_before_it_is_in_force() {
    let db = Db::open(&temp_dir("text-cases")).unwrap();
    let ok = text_rule("emoji", "*", "flag", &["好 😀"]);
    assert!(db.gate_add_rule(3, ok).await.is_ok());
    let bad = text_rule("emoji", "*", "flag", &["no emoji here"]);
    assert!(matches!(
        db.gate_add_rule(3, bad.clone()).await,
        Err(Error::BadRule(c)) if c == "case_failed"
    ));
    let mut candidate = bad;
    candidate.hook.status = "candidate".into();
    let r = db.gate_add_rule(3, candidate).await.unwrap();
    assert!(
        !db.gate_text_rules(3)
            .await
            .unwrap()
            .iter()
            .any(|t| t.id == r.id),
        "a candidate is not run"
    );
}

// FR-rule-1
#[tokio::test]
async fn a_rule_about_text_is_checked_against_the_vocabulary() {
    let db = Db::open(&temp_dir("text-vocab")).unwrap();
    let code = |r: NewGateRule| async {
        match db.gate_add_rule(3, r).await {
            Err(Error::BadRule(c)) => c,
            other => format!("{other:?}"),
        }
    };
    assert_eq!(
        code(text_rule("nope", "*", "flag", &[])).await,
        "bad_action"
    );
    assert_eq!(code(text_rule("length", "9", "fix", &[])).await, "bad_how");
    assert_eq!(
        code(text_rule("pattern", "(", "flag", &[])).await,
        "bad_pattern"
    );
    let mut r = text_rule("emoji", "*", "flag", &[]);
    r.hook.phase = "before".into();
    assert_eq!(code(r).await, "bad_phase");
    let mut perm = NewGateRule {
        category: "file".into(),
        action: "read".into(),
        target: "/x".into(),
        machine: "*".into(),
        result: "ask".into(),
        note: String::new(),
        enabled: true,
        hook: Hook::default(),
    };
    perm.hook.how = "fix".into();
    assert_eq!(code(perm).await, "bad_how");
}

// FR-rule-10
#[tokio::test]
async fn a_change_makes_a_version_and_can_be_taken_back() {
    let db = Db::open(&temp_dir("text-version")).unwrap();
    let r = db
        .gate_add_rule(3, text_rule("contains", "foo", "fix", &[]))
        .await
        .unwrap();
    assert_eq!((r.hook.version, r.hook.prev.is_empty()), (1, true));
    assert!(db.gate_restore_rule(r.id).await.unwrap().is_none());
    // only turning it off is not a new version
    let mut off = text_rule("contains", "foo", "fix", &[]);
    off.enabled = false;
    let r1 = db.gate_update_rule(r.id, off).await.unwrap().unwrap();
    assert_eq!(r1.hook.version, 1);
    let mut changed = text_rule("contains", "bar", "fix", &[]);
    changed.enabled = false;
    let r2 = db.gate_update_rule(r.id, changed).await.unwrap().unwrap();
    assert_eq!((r2.hook.version, r2.target.as_str()), (2, "bar"));
    let back = db.gate_restore_rule(r.id).await.unwrap().unwrap();
    assert_eq!((back.hook.version, back.target.as_str()), (3, "foo"));
    assert!(!back.enabled, "what is not meaning stays as it is");
}

#[tokio::test]
async fn cases_are_added_once_and_the_oldest_go_first() {
    let db = Db::open(&temp_dir("text-addcase")).unwrap();
    let mut c = text_rule("emoji", "*", "flag", &[]);
    c.hook.status = "candidate".into();
    let r = db.gate_add_rule(3, c).await.unwrap();
    db.gate_add_case(r.id, "a 😀".into()).await.unwrap();
    let got = db
        .gate_add_case(r.id, "a 😀".into())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(got.hook.cases, ["a 😀"]);
    for i in 0..25 {
        db.gate_add_case(r.id, format!("{i} 😀")).await.unwrap();
    }
    let got = db
        .gate_add_case(r.id, "last 😀".into())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(got.hook.cases.len(), 20);
    assert_eq!(got.hook.cases.last().map(String::as_str), Some("last 😀"));
    assert!(db.gate_add_case(9999, "x".into()).await.unwrap().is_none());
}
