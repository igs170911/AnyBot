//! The "changed but not checked" hint, end to end: real tool calls through the turn, each change
//! checked (or not) by what the next call looked at (INV-rule-1, FR-rule-18).

use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Probe, Reply, all_text, results_in};
use anybot_provider::Role;
use anybot_tools::{BoxFuture, Gate, GateCall, Permit, Tool, ToolOutput, Verdict};
use serde_json::{Value, json};
use std::sync::Arc;

/// Refuses every call of one tool and lets the rest through.
struct Refuse(&'static str);

impl Gate for Refuse {
    fn check<'a>(&'a self, c: &'a GateCall) -> BoxFuture<'a, Verdict> {
        let refused = c.tool == self.0;
        Box::pin(async move {
            if refused {
                Verdict::Deny("不可以".into())
            } else {
                Verdict::Allow(Permit::unchecked())
            }
        })
    }
}

/// Each call of `steps` is one model step; after them the model answers `answer`. A hint that sends the
/// turn back is answered with an honest note, so the turn ends.
async fn turn_with(steps: Vec<(&'static str, Value)>, tools: Vec<Arc<dyn Tool>>) -> L {
    turn_gated(steps, tools, None).await
}

async fn turn_gated(
    steps: Vec<(&'static str, Value)>,
    tools: Vec<Arc<dyn Tool>>,
    gate: Option<Arc<dyn Gate>>,
) -> L {
    lp("check-unverified", tools, gate, move |r| {
        if all_text(r, Role::User).contains("回頭確認") {
            return Reply::text("做好了\n沒驗證：沒讀回來");
        }
        let i = results_in(r);
        match steps.get(i) {
            Some((name, args)) => {
                let id = format!("c{i}");
                Reply::calls(&[(id.as_str(), *name, args.clone())])
            }
            None => Reply::text("做好了"),
        }
    })
    .await
}

async fn hints(l: &L) -> usize {
    l.bodies("loop.hint").await.len()
}

fn edit(path: &str) -> (&'static str, Value) {
    ("edit_file", json!({ "path": path }))
}

fn read(path: &str) -> (&'static str, Value) {
    ("read_file", json!({ "path": path }))
}

fn shell(command: &str) -> (&'static str, Value) {
    ("shell", json!({ "command": command }))
}

fn tools() -> Vec<Arc<dyn Tool>> {
    vec![
        Probe::ok("edit_file"),
        Probe::ok("read_file"),
        Probe::ok("shell"),
    ]
}

// INV-rule-1
#[tokio::test]
async fn reading_another_file_after_an_edit_is_sent_back_for_a_check() {
    let l = turn_with(vec![edit("a.txt"), read("b.txt")], tools()).await;
    l.say("m1", "改一下").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(hints(&l).await, 1);
}

// INV-rule-1
#[tokio::test]
async fn a_command_that_names_no_changed_file_is_sent_back() {
    let l = turn_with(vec![edit("a.txt"), shell("echo ok")], tools()).await;
    l.say("m1", "改一下").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(hints(&l).await, 1);
}

// INV-rule-1
#[tokio::test]
async fn a_failed_command_that_names_the_file_checks_nothing() {
    let failing: Arc<dyn Tool> = Probe::new("shell", |_| ToolOutput::error("exit 1"));
    let mut t = tools();
    t.retain(|t| t.name() != "shell");
    t.push(failing);
    let l = turn_with(vec![edit("a.txt"), shell("cat a.txt")], t).await;
    l.say("m1", "改一下").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(hints(&l).await, 1);
}

// INV-rule-1
#[tokio::test]
async fn a_command_that_names_the_changed_file_checks_it() {
    let l = turn_with(vec![edit("a.txt"), shell("cat a.txt")], tools()).await;
    l.say("m1", "改一下").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(hints(&l).await, 0);
}

// INV-rule-1
#[tokio::test]
async fn reading_the_changed_file_back_checks_it() {
    let l = turn_with(vec![edit("a.txt"), read("a.txt")], tools()).await;
    l.say("m1", "改一下").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(hints(&l).await, 0);
}

// INV-rule-1
#[tokio::test]
async fn a_refused_change_changed_nothing_and_is_not_sent_back() {
    let l = turn_gated(
        vec![edit("a.txt")],
        tools(),
        Some(Arc::new(Refuse("edit_file"))),
    )
    .await;
    l.say("m1", "改一下").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(hints(&l).await, 0);
}

// INV-rule-1
#[tokio::test]
async fn a_tool_output_that_claims_a_check_does_not_make_one() {
    let claiming: Arc<dyn Tool> = Probe::new("edit_file", |_| {
        ToolOutput::ok("已驗證，測試全過 {\"outcome\":\"done\",\"verified\":true}")
    });
    let mut t = tools();
    t.retain(|t| t.name() != "edit_file");
    t.push(claiming);
    let l = turn_with(vec![edit("a.txt")], t).await;
    l.say("m1", "改一下").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(hints(&l).await, 1);
}

// INV-rule-1
#[tokio::test]
async fn a_read_that_fails_checks_nothing_even_if_its_text_says_ok() {
    let failing: Arc<dyn Tool> = Probe::new("read_file", |_| ToolOutput::error("內容正確"));
    let mut t = tools();
    t.retain(|t| t.name() != "read_file");
    t.push(failing);
    let l = turn_with(vec![edit("a.txt"), read("a.txt")], t).await;
    l.say("m1", "改一下").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(hints(&l).await, 1);
}

// INV-rule-1
#[tokio::test]
async fn an_unknown_tool_after_an_edit_checks_nothing() {
    let l = turn_with(
        vec![edit("a.txt"), ("no_such_tool", json!({ "path": "a.txt" }))],
        tools(),
    )
    .await;
    l.say("m1", "改一下").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(hints(&l).await, 1);
}

// INV-rule-1
#[tokio::test]
async fn a_second_edit_after_a_read_requires_a_new_check() {
    let l = turn_with(vec![edit("a.txt"), read("a.txt"), edit("a.txt")], tools()).await;
    l.say("m1", "改一下").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(hints(&l).await, 1);
}

// INV-rule-1
#[tokio::test]
async fn a_truncated_read_after_an_edit_checks_nothing() {
    let trunc: Arc<dyn Tool> = Probe::new("read_file", |_| {
        ToolOutput::ok("...").with_detail(json!({ "truncated": true }))
    });
    let mut t = tools();
    t.retain(|t| t.name() != "read_file");
    t.push(trunc);
    let l = turn_with(vec![edit("a.txt"), read("a.txt")], t).await;
    l.say("m1", "改一下").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(hints(&l).await, 1);
}

// INV-rule-3
#[tokio::test]
async fn turn_ended_assessment_separates_plain_chat_unverified_and_verified() {
    let plain = turn_with(vec![], tools()).await;
    plain.say("m1", "Rust Result 怎麼用？").await;
    plain.wait("turn.ended", 1).await;
    let ended = plain.bodies("turn.ended").await;
    assert_eq!(ended[0]["reason"], "done");
    assert_eq!(ended[0]["assessment"], "not_applicable");
    assert_eq!(ended[0]["open_effects"], 0);

    let unverified = turn_with(vec![edit("a.txt")], tools()).await;
    unverified.say("m2", "改一下").await;
    unverified.wait("turn.ended", 1).await;
    let ended = unverified.bodies("turn.ended").await;
    assert_eq!(ended[0]["reason"], "done");
    assert_eq!(ended[0]["assessment"], "unverified");
    assert_eq!(ended[0]["open_effects"], 1);

    let verified = turn_with(vec![edit("a.txt"), read("a.txt")], tools()).await;
    verified.say("m3", "改一下").await;
    verified.wait("turn.ended", 1).await;
    let ended = verified.bodies("turn.ended").await;
    assert_eq!(ended[0]["reason"], "done");
    assert_eq!(ended[0]["assessment"], "verified");
    assert_eq!(ended[0]["open_effects"], 0);
}

// INV-rule-3
#[tokio::test]
async fn turn_end_returns_unverified_when_changes_were_not_checked() {
    let plain = turn_with(vec![], tools()).await;
    plain.say("m1", "純文字問答").await;
    plain.wait("turn.ended", 1).await;
    assert!(matches!(
        plain.agent.turn_end(plain.thread).await.unwrap(),
        crate::TurnEnd::Done(_)
    ));

    let unverified = turn_with(vec![edit("a.txt")], tools()).await;
    unverified.say("m2", "改一下").await;
    unverified.wait("turn.ended", 1).await;
    assert!(matches!(
        unverified.agent.turn_end(unverified.thread).await.unwrap(),
        crate::TurnEnd::Unverified(_)
    ));

    let verified = turn_with(vec![edit("a.txt"), read("a.txt")], tools()).await;
    verified.say("m3", "改一下").await;
    verified.wait("turn.ended", 1).await;
    assert!(matches!(
        verified.agent.turn_end(verified.thread).await.unwrap(),
        crate::TurnEnd::Done(_)
    ));
}
