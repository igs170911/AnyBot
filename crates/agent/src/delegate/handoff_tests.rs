//! Tests for structured delegation handoff and live blocking-card relay (INV-ask-2).

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use anybot_provider::Request;
use anybot_store::{Db, Event, NewEvent};
use anybot_tools::{BoxFuture, Gate, GateCall, Permit, ToolOutput, Verdict};
use serde_json::{Value, json};

use super::handoff::{is_incomplete_assessment, summarize};
use super::tests::{add_bot, asking, sys};
use crate::agent::Decision;
use crate::projection::project;
use crate::test_support::lp::lp;
use crate::test_support::scripted::{Probe, Reply, results_in};

fn ev(seq: u64, kind: &str, body: &Value) -> Event {
    let mut data = NewEvent::new(kind, "bot", body.to_string());
    data.thread_id = Some(1);
    data.turn_id = Some(1);
    Event {
        seq,
        at_ms: 0,
        data,
    }
}

fn turn_events(extra: Vec<Event>, text: &str, ended_body: &Value) -> Vec<Event> {
    let mut seq = 1;
    let mut out = vec![ev(seq, "turn.started", &json!({}))];
    for mut e in extra {
        seq += 1;
        e.seq = seq;
        out.push(e);
    }
    if !text.is_empty() {
        seq += 1;
        out.push(ev(seq, "text.done", &json!({ "text": text })));
    }
    seq += 1;
    out.push(ev(seq, "turn.ended", ended_body));
    out
}

// INV-ask-2
proptest::proptest! {
    #[test]
    fn incomplete_assessment_rule_never_marks_open_or_unverified_complete(
        open_effects in 0_usize..10,
        tag in proptest::prop_oneof![
            proptest::strategy::Just(None),
            proptest::strategy::Just(Some("verified")),
            proptest::strategy::Just(Some("not_applicable")),
            proptest::strategy::Just(Some("unverified")),
            proptest::strategy::Just(Some("partial")),
            proptest::strategy::Just(Some("blocked")),
            proptest::strategy::Just(Some("failed")),
            proptest::strategy::Just(Some("pending")),
        ],
    ) {
        let incomplete = is_incomplete_assessment(tag, open_effects);
        let should_be_complete =
            open_effects == 0 && matches!(tag, None | Some("verified" | "not_applicable"));
        proptest::prop_assert_eq!(incomplete, !should_be_complete);
    }
}

// INV-ask-2
#[test]
fn unverified_done_and_timed_out_turns_carry_structured_context() {
    let events = turn_events(
        vec![ev(
            0,
            "tool.finished",
            &json!({
                "id": "c1",
                "name": "edit",
                "outcome": "denied",
                "error_kind": "permission_denied",
                "text": "blocked by rule"
            }),
        )],
        "只改了一半",
        &json!({
            "reason": "done",
            "assessment": "unverified",
            "open_effects": 1,
            "steps": 3
        }),
    );
    let mut link = json!({ "kind": "asked_bot" });
    let out = summarize("乙", &events, &project(&events), &mut link);
    assert!(out.is_error, "unverified sub-turn must not look completed");
    assert_eq!(link["delegation_status"], "incomplete");
    assert_eq!(link["assessment"], "unverified");
    assert_eq!(link["open_effects"], 1);
    assert_eq!(link["steps"], 3);
    assert!(out.text.contains("只改了一半"));
    assert!(out.text.contains("permission_denied"));

    let ok_events = turn_events(
        vec![],
        "全部完成",
        &json!({
            "reason": "done",
            "assessment": "verified",
            "open_effects": 0,
            "steps": 2
        }),
    );
    let mut ok_link = json!({ "kind": "asked_bot" });
    let ok_out = summarize("乙", &ok_events, &project(&ok_events), &mut ok_link);
    assert!(!ok_out.is_error);
    assert_eq!(ok_out.text, "全部完成");
    assert_eq!(ok_link["delegation_status"], "completed");

    let timeout_events = turn_events(
        vec![ev(
            0,
            "turn.note",
            &json!({ "text": anybot_core::coded("note_nobody_answered", &[]) }),
        )],
        "做到第 4 步卡住",
        &json!({ "reason": "stopped", "steps": 4, "open_effects": 0 }),
    );
    let mut to_link = json!({ "kind": "asked_bot" });
    let to_out = summarize(
        "乙",
        &timeout_events,
        &project(&timeout_events),
        &mut to_link,
    );
    assert!(to_out.is_error);
    assert_eq!(to_link["delegation_status"], "timed_out");
    assert!(to_out.text.contains("逾時"));
    assert!(to_out.text.contains("做到第 4 步卡住"));
}

// INV-ask-2
#[tokio::test]
async fn sub_bot_pause_and_timeout_relay_progress_and_context_to_parent() {
    let probe = Probe::new("work", |_| ToolOutput::error("找不到設定檔"));
    let rule = |r: &Request| {
        if sys(r).contains("你是測試") {
            return if results_in(r) == 0 {
                asking("乙", "幫忙設定")
            } else {
                Reply::text("我已知悉乙未完成，改由我自己向使用者回報")
            };
        }
        Reply::calls(&[("w1", "work", json!({}))])
    };
    let l = lp("ask-pause-timeout", vec![probe], None, rule).await;
    let b = add_bot(&l, "乙").await;
    l.db.set_setting(
        "bot.max_steps",
        anybot_store::Target::Bot(b),
        json!(1),
        "test",
    )
    .await
    .unwrap();
    *crate::agent::lock(&l.agent.inner.pause_wait) = Duration::from_millis(250);

    l.say("c1", "請找乙設定").await;
    l.wait("turn.ended", 1).await;

    let progress = l.bodies("tool.progress").await;
    assert!(
        progress.iter().any(|p| p["detail"]["waiting"] == "limit"),
        "parent must receive live waiting notice when sub-bot pauses: {progress:?}"
    );
    let done = l.bodies("tool.finished").await;
    assert_eq!(done[0]["outcome"], "failed");
    assert_eq!(done[0]["detail"]["delegation_status"], "timed_out");
    let text = done[0]["text"].as_str().unwrap();
    assert!(text.contains("逾時"), "{text}");
    assert!(text.contains("找不到設定檔"), "{text}");
}

// INV-ask-2
#[tokio::test]
async fn sub_bot_pause_resolved_relays_resumed_and_completes() {
    let probe = Probe::new("ping", |_| ToolOutput::ok("pong"));
    let rule = |r: &Request| {
        if sys(r).contains("你是測試") {
            return if results_in(r) == 0 {
                asking("乙", "跑兩步")
            } else {
                Reply::text("主 Bot 收尾")
            };
        }
        if results_in(r) == 0 {
            Reply::calls(&[("p1", "ping", json!({}))])
        } else {
            Reply::text("乙做完了")
        }
    };
    let l = lp("ask-pause-resume", vec![probe], None, rule).await;
    let b = add_bot(&l, "乙").await;
    l.db.set_setting(
        "bot.max_steps",
        anybot_store::Target::Bot(b),
        json!(1),
        "test",
    )
    .await
    .unwrap();

    l.say("c1", "叫乙跑").await;
    // Wait until the parent thread receives the live waiting notification from the sub-bot.
    let sub_thread = loop {
        let progress = l.bodies("tool.progress").await;
        if let Some(p) = progress.iter().find(|p| p["detail"]["waiting"] == "limit") {
            break p["detail"]["thread_id"].as_i64().unwrap();
        }
        tokio::time::sleep(Duration::from_millis(15)).await;
    };
    assert!(l.agent.decide(sub_thread, Decision::Continue));
    l.wait("turn.ended", 1).await;

    let progress = l.bodies("tool.progress").await;
    assert!(
        progress
            .iter()
            .any(|p| p["text"].as_str().is_some_and(|t| t.contains("繼續執行"))),
        "parent must receive resumed notice after user resolves sub-bot card: {progress:?}"
    );
    let done = l.bodies("tool.finished").await;
    assert_eq!(done[0]["outcome"], "done");
    assert_eq!(done[0]["text"], "乙做完了");
    assert_eq!(done[0]["detail"]["delegation_status"], "completed");
}

/// A gate that puts a card up for `ping` the way the real one does (`gate.asked`,
/// then `gate.decided` once the test lets it go), and lets the rest run at once.
struct Cards {
    db: OnceLock<Db>,
    go: tokio::sync::Notify,
}

impl Cards {
    async fn write(&self, kind: &str, call: &GateCall) {
        let body = json!({ "id": call.call_id, "tool": call.tool });
        let mut e = NewEvent::new(kind, "bot", body.to_string());
        e.thread_id = Some(call.thread_id);
        e.turn_id = Some(call.turn_id);
        if let Some(db) = self.db.get() {
            db.append(e).await.unwrap();
        }
    }
}

impl Gate for Cards {
    fn check<'a>(&'a self, call: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async move {
            if call.tool == "ping" {
                self.write("gate.asked", call).await;
                self.go.notified().await;
                self.write("gate.decided", call).await;
            }
            Verdict::Allow(Permit::unchecked())
        })
    }
}

// INV-ask-2: a card of the Bot that was asked is passed on at once. The line is for
// a person: they open the other conversation and read there what it wants to do; the
// program's name for the tool tells them nothing (docs/UI.md: tools are called by what they do).
#[tokio::test]
async fn the_line_shown_while_the_asked_bot_waits_for_approval_names_no_tool() {
    let probe = Probe::new("ping", |_| ToolOutput::ok("pong"));
    let rule = |r: &Request| {
        if sys(r).contains("你是測試") {
            return if results_in(r) == 0 {
                asking("乙", "跑一步")
            } else {
                Reply::text("主 Bot 收尾")
            };
        }
        if results_in(r) == 0 {
            Reply::calls(&[("p1", "ping", json!({}))])
        } else {
            Reply::text("乙做完了")
        }
    };
    let gate = Arc::new(Cards {
        db: OnceLock::new(),
        go: tokio::sync::Notify::new(),
    });
    let l = lp("ask-approval-line", vec![probe], Some(gate.clone()), rule).await;
    gate.db.set(l.db.clone()).unwrap();
    add_bot(&l, "乙").await;

    l.say("c1", "叫乙跑").await;
    let line = loop {
        let progress = l.bodies("tool.progress").await;
        let waiting = progress
            .iter()
            .find(|p| p["detail"]["waiting"] == "approval");
        if let Some(text) = waiting.and_then(|p| p["text"].as_str()) {
            break text.to_owned();
        }
        tokio::time::sleep(Duration::from_millis(15)).await;
    };
    gate.go.notify_one();
    l.wait("turn.ended", 1).await;

    assert!(line.contains("「乙」") && line.contains("核准"), "{line}");
    assert!(!line.contains("ping"), "{line}");
    assert_eq!(l.bodies("tool.finished").await[0]["text"], "乙做完了");
}
