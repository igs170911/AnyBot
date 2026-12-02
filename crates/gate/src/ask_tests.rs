//! Tests of the approval card: its content, the buttons, timing out and stopping.

use std::time::Duration;

use anybot_store::Target;
use anybot_tools::Gate;
use anybot_tools::test_support::{Setup, setup};
use serde_json::{Value, json};
use tokio::sync::watch;

use super::{Choice, shown};
use crate::{GateCall, PermissionGate, Verdict, now_ms};

fn call(s: &Setup, id: &str, tool: &str, args: Value) -> (GateCall, watch::Sender<bool>) {
    let (tx, stop) = watch::channel(false);
    let c = GateCall {
        bot_id: s.bot,
        thread_id: s.thread,
        turn_id: 1,
        step: 1,
        call_id: id.into(),
        tool: tool.into(),
        category: None,
        args,
        stop,
    };
    (c, tx)
}

async fn gate(name: &str) -> (PermissionGate, Setup) {
    let s = setup(name, 1).await;
    (PermissionGate::new(s.db.clone(), "/h/u".into()), s)
}

async fn bodies(s: &Setup, kind: &str) -> Vec<Value> {
    let events = s.db.read_since(0, 1000).await.unwrap();
    events
        .into_iter()
        .filter(|e| e.data.kind == kind)
        .map(|e| serde_json::from_str(&e.data.body).unwrap())
        .collect()
}

/// The card of call `id`, once it is open and its event is stored.
async fn card(g: &PermissionGate, s: &Setup, id: &str) -> Value {
    for _ in 0..300 {
        let open = g.inner.pending.lock().unwrap().keys().any(|k| k.2 == id);
        let found = bodies(s, "gate.asked")
            .await
            .into_iter()
            .find(|b| b["id"] == id);
        if let (true, Some(b)) = (open, found) {
            return b;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no card for {id}");
}

fn edit(category: &str, action: &str, target: &str) -> (String, String, String, String) {
    (category.into(), action.into(), target.into(), "*".into())
}

// FR-gate-13
#[test]
fn every_button_has_a_code_that_parses_back() {
    for (c, code) in [
        (Choice::AllowOnce, "allow_once"),
        (Choice::AllowAlways, "allow_always"),
        (Choice::DenyOnce, "deny_once"),
        (Choice::DenyAlways, "deny_always"),
    ] {
        assert_eq!(c.name(), code);
        assert_eq!(Choice::parse(code), Some(c));
    }
    assert_eq!(Choice::parse("maybe"), None);
    assert_eq!(Choice::parse(""), None);
}

#[test]
fn only_the_allow_buttons_allow() {
    assert!(Choice::AllowOnce.allows() && Choice::AllowAlways.allows());
    assert!(!Choice::DenyOnce.allows() && !Choice::DenyAlways.allows());
}

// FR-gate-12
#[test]
fn the_card_shows_the_command_path_url_or_app_before_anything_else() {
    assert_eq!(
        shown("shell", &json!({"command": "ls -l", "path": "/x"})),
        "ls -l"
    );
    assert_eq!(shown("read_file", &json!({"path": "/x/y"})), "/x/y");
    assert_eq!(
        shown("browser", &json!({"url": "https://a.b"})),
        "https://a.b"
    );
    assert_eq!(shown("screen", &json!({"app": "Firefox"})), "Firefox");
}

#[test]
fn a_call_without_those_shows_the_tool_name_and_arguments() {
    assert_eq!(shown("now", &json!({})), "now");
    assert_eq!(shown("calc", &json!({"x": 1})), r#"calc {"x":1}"#);
    assert_eq!(shown("odd", &json!({"command": 5})), r#"odd {"command":5}"#);
}

// FR-gate-12, FR-gate-15, NFR-gate-5
#[tokio::test]
async fn the_card_says_what_is_asked_why_and_when_it_runs_out() {
    let (g, s) = gate("ask-card").await;
    let (c, _tx) = call(&s, "c1", "shell", json!({"command": "make test"}));
    let before = now_ms();
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    let b = card(&g, &s, "c1").await;
    assert_eq!(
        (b["tool"].as_str(), b["shown"].as_str(), b["why"].as_str()),
        (Some("shell"), Some("make test"), Some("no_rule"))
    );
    assert_eq!(b["thread_id"], s.thread);
    assert_eq!(b["actions"][0]["category"], "command");
    assert_eq!(b["actions"][0]["outcome"], "ask");
    assert_eq!(b["rule"], Value::Null);
    assert_eq!(b["allow_always"], true);
    let left = b["deadline_ms"].as_i64().unwrap() - before;
    assert!(
        (29 * 60_000..=31 * 60_000).contains(&left),
        "the default is 30 minutes: {left}"
    );
    g.answer(s.thread, 1, "c1", Choice::DenyOnce, &[]).unwrap();
    w.await.unwrap();
}

// FR-gate-15
#[tokio::test]
async fn the_wait_comes_from_the_system_setting_in_minutes() {
    let (g, s) = gate("ask-setting").await;
    s.db.set_setting("gate.ask_timeout_min", Target::System, json!(5), "t")
        .await
        .unwrap();
    assert_eq!(g.wait_time().await, Duration::from_secs(300));
    let g = g.with_timeout(Duration::from_millis(7));
    assert_eq!(
        g.wait_time().await,
        Duration::from_millis(7),
        "the test timeout wins"
    );
}

#[tokio::test]
async fn allow_once_allows_without_growing_rules() {
    let (g, s) = gate("ask-once").await;
    let n = s.db.gate_rules(s.bot).await.unwrap().len();
    let (c, _tx) = call(&s, "c1", "shell", json!({"command": "make test"}));
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    card(&g, &s, "c1").await;
    assert!(
        g.answer(
            s.thread,
            1,
            "c1",
            Choice::AllowOnce,
            &[edit("command", "run", "make")]
        )
        .unwrap()
    );
    assert!(matches!(w.await.unwrap(), Verdict::Allow(_)));
    assert_eq!(
        s.db.gate_rules(s.bot).await.unwrap().len(),
        n,
        "edits only count for the always buttons"
    );
}

#[tokio::test]
async fn deny_always_saves_every_edited_rule_as_a_block() {
    let (g, s) = gate("ask-denyalways").await;
    let (c, _tx) = call(&s, "c1", "shell", json!({"command": "make test"}));
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    card(&g, &s, "c1").await;
    let edits = [
        edit("command", "run", "make"),
        edit("command", "run", "ninja"),
    ];
    assert!(
        g.answer(s.thread, 1, "c1", Choice::DenyAlways, &edits)
            .unwrap()
    );
    assert!(matches!(w.await.unwrap(), Verdict::Deny(_)));
    let rules = s.db.gate_rules(s.bot).await.unwrap();
    for t in ["make", "ninja"] {
        let r = rules.iter().find(|r| r.target == t).unwrap();
        assert_eq!((r.result.as_str(), r.action.as_str()), ("block", "run"));
    }
    assert_eq!(
        bodies(&s, "gate.answered").await[0]["choice"],
        "deny_always"
    );
}

#[tokio::test]
async fn one_bad_edit_refuses_the_whole_answer_and_the_card_stays_open() {
    let (g, s) = gate("ask-badedit").await;
    let (c, _tx) = call(&s, "c1", "shell", json!({"command": "make"}));
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    card(&g, &s, "c1").await;
    let n = s.db.gate_rules(s.bot).await.unwrap().len();
    let edits = [edit("command", "run", "make"), edit("command", "run", " ")];
    assert_eq!(
        g.answer(s.thread, 1, "c1", Choice::AllowAlways, &edits),
        Err("bad_target")
    );
    assert_eq!(s.db.gate_rules(s.bot).await.unwrap().len(), n);
    assert!(g.inner.pending.lock().unwrap().keys().any(|k| k.2 == "c1"));
    g.answer(s.thread, 1, "c1", Choice::DenyOnce, &[]).unwrap();
    w.await.unwrap();
}

#[tokio::test]
async fn an_answer_for_a_card_that_is_not_open_is_false() {
    let (g, s) = gate("ask-noopen").await;
    assert_eq!(
        g.answer(s.thread, 1, "nope", Choice::AllowOnce, &[]),
        Ok(false)
    );
}

// FR-gate-22
#[tokio::test]
async fn an_answer_names_the_thread_turn_and_call() {
    let (g, s) = gate("ask-key").await;
    let (c, _tx) = call(&s, "c1", "shell", json!({"command": "make"}));
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    card(&g, &s, "c1").await;
    assert_eq!(
        g.answer(s.thread + 1, 1, "c1", Choice::AllowOnce, &[]),
        Ok(false)
    );
    assert_eq!(
        g.answer(s.thread, 2, "c1", Choice::AllowOnce, &[]),
        Ok(false)
    );
    assert_eq!(
        g.answer(s.thread, 1, "c2", Choice::AllowOnce, &[]),
        Ok(false)
    );
    assert_eq!(
        g.answer(s.thread, 1, "c1", Choice::AllowOnce, &[]),
        Ok(true)
    );
    assert!(matches!(w.await.unwrap(), Verdict::Allow(_)));
}

#[tokio::test]
async fn a_card_nobody_answers_ends_as_a_refusal_with_a_timeout_event() {
    let (g, s) = gate("ask-timeout").await;
    let g = g.with_timeout(Duration::from_millis(40));
    let (c, _tx) = call(&s, "c1", "shell", json!({"command": "make"}));
    let Verdict::Deny(why) = g.check(&c).await else {
        panic!("not denied");
    };
    assert!(why.contains("no answer in time"), "{why}");
    assert_eq!(bodies(&s, "gate.answered").await[0]["choice"], "timeout");
    assert!(g.inner.pending.lock().unwrap().is_empty());
}

#[tokio::test]
async fn pressing_stop_ends_the_card_as_stopped() {
    let (g, s) = gate("ask-stop").await;
    let (c, tx) = call(&s, "c1", "shell", json!({"command": "make"}));
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    card(&g, &s, "c1").await;
    tx.send_replace(true);
    let Verdict::Deny(why) = w.await.unwrap() else {
        panic!("not denied");
    };
    assert_eq!(why, "stopped");
    assert_eq!(bodies(&s, "gate.answered").await[0]["choice"], "stopped");
    assert_eq!(
        g.answer(s.thread, 1, "c1", Choice::AllowOnce, &[]),
        Ok(false)
    );
}

#[tokio::test]
async fn dropping_the_waiting_call_takes_its_card_off_the_list() {
    let (g, s) = gate("ask-drop").await;
    let (c, _tx) = call(&s, "c1", "shell", json!({"command": "make"}));
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    card(&g, &s, "c1").await;
    w.abort();
    let _ = w.await;
    assert!(g.inner.pending.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_refusal_is_remembered_for_the_same_call() {
    let (g, s) = gate("ask-remember").await;
    let args = json!({"command": "make"});
    let (c, _tx) = call(&s, "c1", "shell", args.clone());
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    card(&g, &s, "c1").await;
    g.answer(s.thread, 1, "c1", Choice::DenyOnce, &[]).unwrap();
    let Verdict::Deny(why) = w.await.unwrap() else {
        panic!("not denied");
    };
    assert_eq!(why, "the user refused this");
    let (again, _tx2) = call(&s, "c2", "shell", args);
    assert!(matches!(g.check(&again).await, Verdict::Deny(_)));
    assert_eq!(bodies(&s, "gate.asked").await.len(), 1, "no second card");
}
