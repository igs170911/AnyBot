//! Tests of the gate's rule storage.

use crate::test_support::temp_dir;
use crate::{Db, Error, NewGateRule};

fn rule(target: &str, result: &str) -> NewGateRule {
    NewGateRule {
        category: "file".into(),
        action: "read".into(),
        target: target.into(),
        machine: "*".into(),
        result: result.into(),
        note: String::new(),
        enabled: true,
        hook: Default::default(),
    }
}

// FR-gate-4, FR-gate-6, FR-gate-7, FR-set-8
#[tokio::test]
async fn a_bot_gets_a_copy_of_the_template_once() {
    let db = Db::open(&temp_dir("gate-seed")).unwrap();
    let template = db.gate_rules(0).await.unwrap();
    assert!(template.len() > 30);
    assert!(
        template
            .iter()
            .any(|r| r.target == "~/.ssh/**" && r.result == "block")
    );
    assert!(template.iter().any(|r| r.target == "{workdir}/**"));
    let mine = db.gate_rules(7).await.unwrap();
    assert_eq!(mine.len(), template.len());
    // changing the template later does not touch a Bot that has its copy
    db.gate_add_rule(0, rule("/x/**", "ask")).await.unwrap();
    assert_eq!(db.gate_rules(7).await.unwrap().len(), mine.len());
    assert_eq!(db.gate_rules(8).await.unwrap().len(), mine.len() + 1);
}

// FR-gate-4
#[tokio::test]
async fn rules_are_added_changed_and_deleted() {
    let db = Db::open(&temp_dir("gate-crud")).unwrap();
    let r = db.gate_add_rule(3, rule("/a/**", "allow")).await.unwrap();
    assert_eq!((r.bot_id, r.hits, r.enabled), (3, 0, true));
    let mut edit = rule("/b/**", "block");
    edit.enabled = false;
    let r2 = db.gate_update_rule(r.id, edit).await.unwrap().unwrap();
    assert_eq!(
        (r2.target.as_str(), r2.result.as_str(), r2.enabled),
        ("/b/**", "block", false)
    );
    assert!(
        db.gate_update_rule(9999, rule("x", "ask"))
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(db.gate_rule_owner(r.id).await.unwrap(), Some(3));
    assert!(db.gate_delete_rule(r.id).await.unwrap());
    assert!(!db.gate_delete_rule(r.id).await.unwrap());
}

#[tokio::test]
async fn a_bad_rule_is_refused_with_a_code() {
    let db = Db::open(&temp_dir("gate-bad")).unwrap();
    let mut bad = rule("x", "ask");
    bad.category = "nope".into();
    match db.gate_add_rule(1, bad).await {
        Err(Error::BadRule(code)) => assert_eq!(code, "bad_category"),
        other => panic!("{other:?}"),
    }
}

// FR-gate-20
#[tokio::test]
async fn hits_are_counted() {
    let db = Db::open(&temp_dir("gate-hits")).unwrap();
    let rules = db.gate_rules(1).await.unwrap();
    let id = rules[0].id;
    db.gate_note_hits(vec![id, id]).await.unwrap();
    let again = db.gate_rules(1).await.unwrap();
    assert_eq!(again[0].hits, 2);
    assert!(again[0].last_hit_ms.is_some());
}

#[tokio::test]
async fn every_change_tells_the_pages() {
    let db = Db::open(&temp_dir("gate-events")).unwrap();
    let r = db.gate_add_rule(4, rule("/a", "ask")).await.unwrap();
    db.gate_update_rule(r.id, rule("/b", "ask")).await.unwrap();
    db.gate_delete_rule(r.id).await.unwrap();
    let events = db.read_since(0, 100).await.unwrap();
    let n = events
        .iter()
        .filter(|e| e.data.kind == "gate.rules_changed" && e.data.bot_id == Some(4))
        .count();
    assert_eq!(n, 3);
}

const MIGRATION_0029: &str = include_str!("../../migrations/0029_harmless_tools.sql");

fn targets(rules: &[crate::GateRule], name: &str) -> usize {
    rules
        .iter()
        .filter(|r| r.category == "tool" && r.target == name)
        .count()
}

#[tokio::test]
async fn an_older_database_gets_the_new_harmless_tools_once() {
    let db = Db::open(&temp_dir("gate-0029")).unwrap();
    // Bot 7: made before #283, so its harmless rule lacks the new tools
    for r in db.gate_rules(7).await.unwrap() {
        if ["work_notes", "ask_user", "activity_search"].contains(&r.target.as_str()) {
            db.gate_delete_rule(r.id).await.unwrap();
        }
    }
    // Bot 8: its user removed the harmless rule altogether
    for r in db.gate_rules(8).await.unwrap() {
        if r.note == "@harmless" {
            db.gate_delete_rule(r.id).await.unwrap();
        }
    }
    for _ in 0..2 {
        db.write(|c| Ok(c.execute_batch(MIGRATION_0029)?))
            .await
            .unwrap();
    }
    let seven = db.gate_rules(7).await.unwrap();
    for name in ["work_notes", "ask_user", "activity_search"] {
        assert_eq!(targets(&seven, name), 1, "{name} added once");
    }
    let eight = db.gate_rules(8).await.unwrap();
    assert_eq!(
        targets(&eight, "work_notes"),
        0,
        "a removed rule stays removed"
    );
}

const MIGRATION_0092: &str = include_str!("../../migrations/0092_review_harmless.sql");

#[tokio::test]
async fn an_older_database_gets_the_tools_of_a_review_allowed_once() {
    let db = Db::open(&temp_dir("gate-0092")).unwrap();
    let names = ["read_changes", "mark_change"];
    for bot in [7, 8] {
        for r in db.gate_rules(bot).await.unwrap() {
            if names.contains(&r.target.as_str()) || (bot == 8 && r.note == "@harmless") {
                db.gate_delete_rule(r.id).await.unwrap();
            }
        }
    }
    for _ in 0..2 {
        db.write(|c| Ok(c.execute_batch(MIGRATION_0092)?))
            .await
            .unwrap();
    }
    for name in names {
        assert_eq!(targets(&db.gate_rules(7).await.unwrap(), name), 1);
        assert_eq!(targets(&db.gate_rules(8).await.unwrap(), name), 0);
    }
}

const MIGRATION_0033: &str = include_str!("../../migrations/0033_skill_harmless.sql");

#[tokio::test]
async fn an_older_database_gets_use_skill_allowed_once() {
    let db = Db::open(&temp_dir("gate-0033")).unwrap();
    for bot in [7, 8] {
        for r in db.gate_rules(bot).await.unwrap() {
            if r.target == "use_skill" || (bot == 8 && r.note == "@harmless") {
                db.gate_delete_rule(r.id).await.unwrap();
            }
        }
    }
    for _ in 0..2 {
        db.write(|c| Ok(c.execute_batch(MIGRATION_0033)?))
            .await
            .unwrap();
    }
    assert_eq!(targets(&db.gate_rules(7).await.unwrap(), "use_skill"), 1);
    assert_eq!(targets(&db.gate_rules(8).await.unwrap(), "use_skill"), 0);
}

const MIGRATION_0035: &str = include_str!("../../migrations/0035_browser_click_type.sql");

fn browser_allows(rules: &[crate::GateRule], action: &str) -> usize {
    rules
        .iter()
        .filter(|r| {
            r.category == "browser" && r.action == action && r.target == "*" && r.result == "allow"
        })
        .count()
}

#[tokio::test]
async fn an_older_bot_gets_the_browser_click_and_type_rules_once() {
    let db = Db::open(&temp_dir("gate-0035")).unwrap();
    // Bot 7 was made before the two rules existed
    for r in db.gate_rules(7).await.unwrap() {
        if r.category == "browser"
            && ["click", "type"].contains(&r.action.as_str())
            && r.result == "allow"
        {
            db.gate_delete_rule(r.id).await.unwrap();
        }
    }
    assert_eq!(browser_allows(&db.gate_rules(7).await.unwrap(), "click"), 0);
    // Bot 8 keeps its copy untouched
    let before = db.gate_rules(8).await.unwrap().len();
    for _ in 0..2 {
        db.write(|c| Ok(c.execute_batch(MIGRATION_0035)?))
            .await
            .unwrap();
    }
    let seven = db.gate_rules(7).await.unwrap();
    assert_eq!(browser_allows(&seven, "click"), 1);
    assert_eq!(browser_allows(&seven, "type"), 1);
    assert_eq!(db.gate_rules(8).await.unwrap().len(), before, "no repeats");
}

const MIGRATION_0050: &str = include_str!("../../migrations/0050_ask_bot_allowed.sql");

fn ask_rules(rules: &[crate::GateRule]) -> usize {
    rules
        .iter()
        .filter(|r| r.category == "bot" && r.action == "ask" && r.result == "allow")
        .count()
}

#[tokio::test]
async fn an_older_bot_gets_asking_another_bot_allowed_once() {
    let db = Db::open(&temp_dir("gate-0050")).unwrap();
    assert_eq!(
        ask_rules(&db.gate_rules(7).await.unwrap()),
        1,
        "new Bots start with it"
    );
    for r in db.gate_rules(7).await.unwrap() {
        if r.category == "bot" {
            db.gate_delete_rule(r.id).await.unwrap();
        }
    }
    db.gate_rules(8).await.unwrap();
    for _ in 0..2 {
        db.write(|c| Ok(c.execute_batch(MIGRATION_0050)?))
            .await
            .unwrap();
    }
    assert_eq!(ask_rules(&db.gate_rules(7).await.unwrap()), 1, "added once");
    assert_eq!(
        ask_rules(&db.gate_rules(8).await.unwrap()),
        1,
        "not doubled"
    );
}

const MIGRATION_0051: &str = include_str!("../../migrations/0051_screen_rules.sql");

fn screen_rules(rules: &[crate::GateRule]) -> Vec<(String, String, String)> {
    let mut v: Vec<_> = rules
        .iter()
        .filter(|r| r.category == "screen")
        .map(|r| (r.action.clone(), r.result.clone(), r.note.clone()))
        .collect();
    v.sort();
    v
}

#[tokio::test]
async fn an_older_bot_gets_the_screen_rules_once_and_loses_the_ask_everything_rule() {
    let db = Db::open(&temp_dir("gate-0051")).unwrap();
    let want = [
        ("look", "allow", "@screen_look"),
        ("operate", "ask", "@payment"),
        ("operate", "block", "@own_web"),
    ]
    .map(|(a, b, c)| (a.to_owned(), b.to_owned(), c.to_owned()));
    assert_eq!(
        screen_rules(&db.gate_rules(7).await.unwrap()),
        want,
        "new Bots start with them"
    );
    // a Bot made before this: only the old rule, which asked about everything
    for r in db.gate_rules(7).await.unwrap() {
        if r.category == "screen" {
            db.gate_delete_rule(r.id).await.unwrap();
        }
    }
    db.write(|c| {
        Ok(c.execute(
            "INSERT INTO gate_rules (bot_id, category, action, target, machine, result, note, enabled, sort, created_ms)
             VALUES (7, 'screen', 'operate', '*', '*', 'ask', '@screen', 1, 99, 0)",
            [],
        )
        .map(|_| ())?)
    })
    .await
    .unwrap();
    for _ in 0..2 {
        db.write(|c| Ok(c.execute_batch(MIGRATION_0051)?))
            .await
            .unwrap();
    }
    assert_eq!(screen_rules(&db.gate_rules(7).await.unwrap()), want);
}

#[tokio::test]
async fn new_bot_default_harmless_rules_include_workflow_and_page() {
    let db = Db::open(&temp_dir("gate-harmless-builtin")).unwrap();
    let rules = db.gate_rules(42).await.unwrap();
    assert_eq!(targets(&rules, "workflow"), 1);
    assert_eq!(targets(&rules, "page"), 1);
}
