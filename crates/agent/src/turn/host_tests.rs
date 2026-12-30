//! An external agent inside the loop: its MCP tool calls, permission
//! questions and own actions are steps that go through the gate, the step
//! limit and stop.

use std::sync::Arc;
use std::time::Duration;

use serde_json::json;

#[cfg(test)]
mod edit_tests;

#[cfg(test)]
mod internal_tests;

#[cfg(test)]
mod blocked_tests;

#[cfg(test)]
mod work_tests;

#[cfg(test)]
mod limit_tests;

use crate::Decision;
use crate::projection::{Item, Status};
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Ask, Probe, Reply};
use anybot_tools::Permit;
use anybot_tools::{BoxFuture, Gate, GateCall, ToolOutput, Verdict};

fn agent_does(asks: Vec<Ask>) -> impl Fn(&anybot_provider::Request) -> Reply + Send + Sync {
    move |_| Reply::text("agent done").asking(asks.clone())
}

fn log(l: &L) -> Vec<String> {
    l.gw.host_log.lock().unwrap().clone()
}

async fn steps(l: &L) -> Vec<(String, String)> {
    let page = l.agent.messages(l.thread, None, 50).await.unwrap();
    page.items
        .into_iter()
        .find_map(|i| match i {
            Item::Bot { looped, .. } => Some(
                looped
                    .steps
                    .into_iter()
                    .map(|s| (s.name, s.state))
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_default()
}

struct Rules;

impl Gate for Rules {
    fn check<'a>(&'a self, c: &'a GateCall) -> BoxFuture<'a, Verdict> {
        let deny = c.tool == "bad" || c.args["command"] == "rm -rf /";
        Box::pin(async move {
            if deny {
                Verdict::Deny("blocked by rule".into())
            } else {
                Verdict::Allow(Permit::unchecked())
            }
        })
    }
}

// FR-loop-19
#[tokio::test]
async fn an_mcp_tool_call_runs_through_the_gate_and_is_a_step() {
    let ok = |name| Probe::new(name, |_| ToolOutput::ok("result"));
    let (look, bad) = (ok("look"), ok("bad"));
    let asks = vec![
        Ask::Tool("look", json!({ "a": 1 })),
        Ask::Tool("bad", json!({})),
    ];
    let l = lp(
        "host-tool",
        vec![look.clone(), bad.clone()],
        Some(Arc::new(Rules)),
        agent_does(asks),
    )
    .await;
    l.say("c1", "go").await;
    l.wait("turn.ended", 1).await;
    assert_eq!((look.count(), bad.count()), (1, 0));
    let got = log(&l);
    assert_eq!(got[0], "tool:result:false");
    assert!(got[1].contains("blocked by rule"), "{got:?}");
    assert!(got[1].ends_with(":true"));
    assert_eq!(
        steps(&l).await,
        [
            ("look".into(), "done".into()),
            ("bad".into(), "denied".into())
        ]
    );
    assert_eq!(l.ended().await["reason"], "done");
    // the model call is step 1, each call after it another step
    assert_eq!(l.ended().await["steps"], 3);
    let kinds = l.kinds().await;
    let at = |name: &str| kinds.iter().position(|x| x == name).unwrap();
    assert!(at("tool.call") < at("tool.started") && at("tool.started") < at("tool.finished"));
}

#[tokio::test]
async fn a_permission_question_is_a_step_and_the_gate_answers_it() {
    let asks = vec![
        Ask::Settled("shell", json!({ "command": "ls" }), true),
        Ask::Permission("shell", json!({ "command": "rm -rf /" })),
    ];
    let l = lp("host-perm", vec![], Some(Arc::new(Rules)), agent_does(asks)).await;
    l.say("c1", "go").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(log(&l), ["permission:true", "permission:false"]);
    assert_eq!(
        steps(&l).await,
        [
            ("shell".into(), "done".into()),
            ("shell".into(), "denied".into())
        ]
    );
    let call = &l.bodies("tool.call").await[0];
    assert_eq!(call["args"]["title"], "title of shell");
}

#[tokio::test]
async fn an_action_the_agent_took_itself_is_counted() {
    let l = lp(
        "host-acted",
        vec![],
        None,
        agent_does(vec![Ask::Acted("read_file")]),
    )
    .await;
    l.say("c1", "go").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(log(&l), ["acted:Go"]);
    assert_eq!(steps(&l).await, [("read_file".into(), "unknown".into())]);
}

// INV-tool-3
#[tokio::test]
async fn an_allowed_call_the_agent_never_reports_is_unknown_not_done() {
    let l = lp(
        "host-unseen",
        vec![],
        Some(Arc::new(Rules)),
        agent_does(vec![Ask::Permission("shell", json!({ "command": "ls" }))]),
    )
    .await;
    l.say("c1", "go").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(log(&l), ["permission:true"]);
    assert_eq!(steps(&l).await, [("shell".into(), "unknown".into())]);
}

// INV-tool-3
#[tokio::test]
async fn a_reported_failure_is_failed_not_done() {
    let l = lp(
        "host-failed",
        vec![],
        Some(Arc::new(Rules)),
        agent_does(vec![Ask::Settled(
            "shell",
            json!({ "command": "ls" }),
            false,
        )]),
    )
    .await;
    l.say("c1", "go").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(steps(&l).await, [("shell".into(), "failed".into())]);
}

// INV-tool-3
#[tokio::test]
async fn an_approved_edit_the_agent_never_reports_leaves_the_turn_unverified() {
    let l = lp(
        "host-unseen-edit",
        vec![],
        Some(Arc::new(Rules)),
        agent_does(vec![Ask::Permission(
            "edit_file",
            json!({ "path": "a.txt" }),
        )]),
    )
    .await;
    l.say("c1", "go").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["assessment"], "unverified");
}

// INV-tool-3
#[tokio::test]
async fn an_edit_the_agent_reports_done_is_verified_only_by_a_read_that_completed() {
    let l = lp(
        "host-edit-read",
        vec![],
        Some(Arc::new(Rules)),
        agent_does(vec![
            Ask::Settled("edit_file", json!({ "path": "a.txt" }), true),
            Ask::Settled("read_file", json!({ "path": "a.txt" }), true),
        ]),
    )
    .await;
    l.say("c1", "go").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["assessment"], "verified");
}

// INV-tool-3
#[tokio::test]
async fn an_edit_that_failed_is_never_verified_by_a_later_read() {
    let l = lp(
        "host-edit-failed",
        vec![],
        Some(Arc::new(Rules)),
        agent_does(vec![
            Ask::Settled("edit_file", json!({ "path": "a.txt" }), false),
            Ask::Settled("read_file", json!({ "path": "a.txt" }), true),
        ]),
    )
    .await;
    l.say("c1", "go").await;
    l.wait("turn.ended", 1).await;
    assert_ne!(l.ended().await["assessment"], "verified");
}

struct Strict;

impl Gate for Strict {
    fn check<'a>(&'a self, _c: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async { Verdict::Allow(Permit::unchecked()) })
    }
    fn would_allow<'a>(&'a self, c: &'a GateCall) -> BoxFuture<'a, bool> {
        Box::pin(async move { c.tool != "shell" })
    }
}

#[tokio::test]
async fn an_action_the_rules_would_not_allow_unasked_stops_the_agent() {
    let asks = vec![Ask::Acted("read_file"), Ask::Acted("shell")];
    let l = lp(
        "host-guard",
        vec![],
        Some(Arc::new(Strict)),
        agent_does(asks),
    )
    .await;
    l.say("c1", "go").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(log(&l), ["acted:Go", "acted:Guard"]);
    assert_eq!(
        steps(&l).await,
        [
            ("read_file".into(), "unknown".into()),
            ("shell".into(), "denied".into())
        ]
    );
}

struct Never;

impl Gate for Never {
    fn check<'a>(&'a self, _c: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async { Verdict::Allow(Permit::unchecked()) })
    }
    fn would_allow<'a>(&'a self, _c: &'a GateCall) -> BoxFuture<'a, bool> {
        Box::pin(async { false })
    }
}

#[tokio::test]
async fn a_file_the_agent_wrote_in_its_own_folder_does_not_stop_it() {
    // Cursor applies its edits by itself; in the empty folder AnyBot made for
    // it they touch none of the person's files, so it goes on
    let asks = vec![Ask::ActedOwn("edit_file"), Ask::Acted("edit_file")];
    let l = lp("host-own", vec![], Some(Arc::new(Never)), agent_does(asks)).await;
    l.say("c1", "go").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(log(&l), ["acted:Go", "acted:Guard"]);
    assert_eq!(
        steps(&l).await,
        [
            ("edit_file".into(), "unknown".into()),
            ("edit_file".into(), "denied".into())
        ]
    );
}

struct BlocksSecrets;

impl Gate for BlocksSecrets {
    fn check<'a>(&'a self, _c: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async { Verdict::Allow(Permit::unchecked()) })
    }
    fn would_allow<'a>(&'a self, _c: &'a GateCall) -> BoxFuture<'a, bool> {
        Box::pin(async { false })
    }
    fn would_block<'a>(&'a self, c: &'a GateCall) -> BoxFuture<'a, bool> {
        Box::pin(async move { c.tool == "read_file" })
    }
}

#[tokio::test]
async fn a_read_the_agent_did_unasked_goes_on_unless_a_rule_blocks_it() {
    // Cursor reads and searches without asking; it already happened, so only
    // a rule that blocks it outright stops the agent
    let asks = vec![
        Ask::Acted("acp_search"),
        Ask::Acted("acp_read"),
        Ask::Acted("read_file"),
    ];
    let l = lp(
        "host-reads",
        vec![],
        Some(Arc::new(Never)),
        agent_does(asks.clone()),
    )
    .await;
    l.say("c1", "go").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(log(&l), ["acted:Go", "acted:Go", "acted:Go"]);
    let l = lp(
        "host-reads-blocked",
        vec![],
        Some(Arc::new(BlocksSecrets)),
        agent_does(asks),
    )
    .await;
    l.say("c1", "go").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(log(&l), ["acted:Go", "acted:Go", "acted:Guard"]);
}

struct Wait(tokio::sync::Notify);

impl Gate for Wait {
    fn check<'a>(&'a self, _c: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async {
            self.0.notified().await;
            Verdict::Allow(Permit::unchecked())
        })
    }
}

#[tokio::test]
async fn a_call_waits_at_the_gate_until_it_is_answered() {
    let look = Probe::ok("look");
    let gate = Arc::new(Wait(tokio::sync::Notify::new()));
    let asks = vec![Ask::Tool("look", json!({}))];
    let l = lp(
        "host-wait",
        vec![look.clone()],
        Some(gate.clone()),
        agent_does(asks),
    )
    .await;
    l.say("c1", "go").await;
    l.wait("tool.call", 1).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!((look.count(), log(&l).len()), (0, 0));
    assert_eq!(steps(&l).await, [("look".into(), "waiting".into())]);
    gate.0.notify_one();
    l.wait("turn.ended", 1).await;
    assert_eq!(
        (look.count(), l.ended().await["reason"].clone()),
        (1, json!("done"))
    );
}

#[tokio::test]
async fn stop_while_a_call_waits_ends_the_turn() {
    let look = Probe::ok("look");
    let gate = Arc::new(Wait(tokio::sync::Notify::new()));
    let asks = vec![Ask::Tool("look", json!({}))];
    let l = lp(
        "host-stop",
        vec![look.clone()],
        Some(gate),
        agent_does(asks),
    )
    .await;
    l.say("c1", "go").await;
    l.wait("tool.call", 1).await;
    assert!(l.agent.stop(l.thread));
    l.wait("turn.ended", 1).await;
    assert_eq!(look.count(), 0);
    assert_eq!(l.ended().await["reason"], "stopped");
    let page = l.agent.messages(l.thread, None, 50).await.unwrap();
    assert!(matches!(
        &page.items[1],
        Item::Bot {
            status: Status::Stopped,
            ..
        }
    ));
}

// FR-loop-19
#[tokio::test]
async fn the_step_limit_applies_to_the_agents_steps() {
    let look = Probe::ok("look");
    let asks: Vec<Ask> = (0..6)
        .map(|n| Ask::Tool("look", json!({ "n": n })))
        .collect();
    let l = lp("host-limit", vec![look.clone()], None, agent_does(asks)).await;
    l.set("bot.max_steps", json!(3)).await;
    l.say("c1", "go").await;
    l.wait("loop.paused", 1).await;
    // the model call and two calls made three steps; the third call waits
    assert_eq!(look.count(), 2);
    assert!(l.agent.decide(l.thread, Decision::Stop));
    l.wait("turn.ended", 1).await;
    assert_eq!(look.count(), 2);
    assert_eq!(l.ended().await["reason"], "stopped");
}

#[tokio::test]
async fn continuing_at_the_limit_lets_the_agent_go_on() {
    let look = Probe::ok("look");
    let asks: Vec<Ask> = (0..4)
        .map(|n| Ask::Tool("look", json!({ "n": n })))
        .collect();
    let l = lp("host-more", vec![look.clone()], None, agent_does(asks)).await;
    l.set("bot.max_steps", json!(3)).await;
    l.say("c1", "go").await;
    l.wait("loop.paused", 1).await;
    assert!(l.agent.decide(l.thread, Decision::Continue));
    l.wait("turn.ended", 1).await;
    assert_eq!(look.count(), 4);
    assert_eq!(l.ended().await["reason"], "done");
}

// FR-loop-19
#[tokio::test]
async fn an_agent_repeating_the_same_call_is_stuck() {
    let look = Probe::ok("look");
    let asks: Vec<Ask> = (0..6)
        .map(|_| Ask::Tool("look", json!({ "n": 1 })))
        .collect();
    let l = lp("host-stuck", vec![look.clone()], None, agent_does(asks)).await;
    l.say("c1", "go").await;
    l.wait("loop.paused", 1).await;
    assert_eq!(l.bodies("loop.paused").await[0]["kind"], "stuck");
    assert_eq!(look.count(), 3, "the third same call is the last");
    assert!(l.agent.decide(l.thread, Decision::Stop));
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "stopped");
}

/// The agent's own report of a call of the shell of AnyBot's server.
fn own_shell() -> Ask {
    Ask::Permission("acp_other", json!({ "title": "anybot: shell" }))
}

// FR-loop-19 INV-turn-9
#[tokio::test]
async fn a_call_the_agent_reports_and_makes_is_counted_once() {
    // it waits for a page and looks how far that is
    let shell = Probe::counted("shell");
    let pause = || Ask::Tool("shell", json!({ "command": "sleep 28; date" }));
    let asks: Vec<Ask> = (0..4).flat_map(|_| [own_shell(), pause()]).collect();
    let l = lp("host-once", vec![shell.clone()], None, agent_does(asks)).await;
    l.say("c1", "go").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done");
    assert_eq!(shell.count(), 4);
    assert!(l.bodies("loop.paused").await.is_empty());
    assert!(l.bodies("loop.hint").await.is_empty());
}

// FR-loop-19 INV-turn-9
#[tokio::test]
async fn an_agent_going_round_in_circles_is_told_before_the_person_is_asked() {
    let look = Probe::ok("look");
    let asks: Vec<Ask> = (0..3)
        .map(|_| Ask::Tool("look", json!({ "n": 1 })))
        .collect();
    let l = lp("host-told", vec![look.clone()], None, agent_does(asks)).await;
    l.say("c1", "go").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done");
    assert!(l.bodies("loop.paused").await.is_empty());
    let said = l.bodies("loop.hint").await;
    assert_eq!(said.len(), 1, "told once: {said:?}");
    let last = log(&l).last().cloned().unwrap_or_default();
    assert!(last.contains(crate::words::STUCK_CHANGE), "{last}");
}
