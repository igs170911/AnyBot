//! Tests of running one tool call: the events around it, what the gate decides, and what the model is told back.

use std::future::pending;
use std::sync::Arc;
use std::time::Duration;

use anybot_provider::{DoneReason, Event, Part, Request};
use anybot_tools::{BoxFuture, Gate, GateCall, MAX_RESULT_CHARS, Permit, ToolOutput, Verdict};
use serde_json::{Value, json};

use crate::SendMode;
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Probe, Reply, results_in};
use crate::words;

/// The results the last request of the model carried: `(text, is_error)`.
fn results(r: &Request) -> Vec<(String, bool)> {
    r.messages
        .iter()
        .flat_map(|m| &m.content)
        .filter_map(|p| match p {
            Part::ToolResult {
                content, is_error, ..
            } => Some((content.clone(), *is_error)),
            _ => None,
        })
        .collect()
}

fn raw_call(id: &str, name: &str, args_json: &str) -> Reply {
    Reply {
        events: vec![
            Event::ToolCall {
                id: id.into(),
                name: name.into(),
                args_json: args_json.into(),
            },
            Event::Done {
                reason: DoneReason::ToolCalls,
            },
        ],
        ..Reply::default()
    }
}

/// One call by `first`, then the answer "好".
async fn one_call(name: &str, tools: Vec<Arc<dyn anybot_tools::Tool>>, first: Reply) -> L {
    let first = std::sync::Mutex::new(Some(first));
    let rule = move |r: &Request| {
        if results_in(r) == 0 {
            first
                .lock()
                .unwrap()
                .take()
                .unwrap_or_else(|| Reply::text("好"))
        } else {
            Reply::text("好")
        }
    };
    let l = lp(name, tools, None, rule).await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    l
}

// INV-step-2
#[tokio::test]
async fn every_call_says_whether_it_only_looks_or_acts() {
    let look = Probe::new("read_file", |_| ToolOutput::ok("x"));
    let act = Probe::new("act", |_| ToolOutput::ok("做好了"));
    let l = lp("exec-step", vec![look.clone(), act.clone()], None, {
        let first = std::sync::Mutex::new(Some(Reply::calls(&[
            ("c1", "read_file", json!({ "path": "a.txt" })),
            ("c2", "act", json!({})),
        ])));
        move |r: &Request| {
            if results_in(r) == 0 {
                first
                    .lock()
                    .unwrap()
                    .take()
                    .unwrap_or_else(|| Reply::text("好"))
            } else {
                Reply::text("好")
            }
        }
    })
    .await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    let calls = l.bodies("tool.call").await;
    let c1 = finished(&calls, "c1");
    let c2 = finished(&calls, "c2");
    assert_eq!(
        (c1["step"]["id"].as_str(), c1["step"]["kind"].as_str()),
        (Some("c1"), Some("observe"))
    );
    assert_eq!(
        (c2["step"]["id"].as_str(), c2["step"]["kind"].as_str()),
        (Some("c2"), Some("act"))
    );
}

// INV-step-3
#[tokio::test]
async fn a_read_of_what_an_act_changed_is_a_verify_that_points_at_the_act() {
    let (edit, read) = (Probe::ok("edit_file"), Probe::ok("read_file"));
    let rule = |r: &Request| match results_in(r) {
        0 => Reply::calls(&[("c1", "edit_file", json!({ "path": "a.txt" }))]),
        1 => Reply::calls(&[("c2", "read_file", json!({ "path": "a.txt" }))]),
        _ => Reply::text("好"),
    };
    let tools: Vec<Arc<dyn anybot_tools::Tool>> = vec![edit.clone(), read.clone()];
    let l = lp("exec-verify", tools, None, rule).await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    let calls = l.bodies("tool.call").await;
    let act_end = l
        .events()
        .await
        .into_iter()
        .find(|e| {
            e.data.kind == "tool.finished"
                && serde_json::from_str::<Value>(&e.data.body).unwrap()["id"] == "c1"
        })
        .map(|e| e.seq)
        .unwrap();
    let second = finished(&calls, "c2");
    assert_eq!(second["step"]["kind"], "verify");
    assert_eq!(second["step"]["depends_on"], json!(["c1"]));
    assert_eq!(
        second["step"]["evidence_refs"],
        json!([format!("event:{act_end}")])
    );
    assert_eq!(finished(&calls, "c1")["step"]["kind"], "act");
}

fn finished(bodies: &[Value], id: &str) -> Value {
    bodies.iter().find(|b| b["id"] == id).cloned().unwrap()
}

// FR-loop-17
#[tokio::test]
async fn a_call_leaves_call_started_and_finished_events_in_that_order() {
    let probe = Probe::new("act", |_| ToolOutput::ok("做好了"));
    let l = one_call(
        "exec-order",
        vec![probe.clone()],
        Reply::calls(&[("c1", "act", json!({"x": 1}))]),
    )
    .await;
    let kinds: Vec<String> = l
        .kinds()
        .await
        .into_iter()
        .filter(|k| k.starts_with("tool."))
        .collect();
    assert_eq!(kinds, ["tool.call", "tool.started", "tool.finished"]);
    let call = &l.bodies("tool.call").await[0];
    assert_eq!(
        (
            call["id"].as_str(),
            call["name"].as_str(),
            call["args"].clone()
        ),
        (Some("c1"), Some("act"), json!({"x": 1}))
    );
    let done = &l.bodies("tool.finished").await[0];
    assert_eq!(
        (done["outcome"].as_str(), done["text"].as_str()),
        (Some("done"), Some("做好了"))
    );
    assert!(done["duration_ms"].is_u64());
    assert_eq!(probe.args_seen.lock().unwrap()[0], json!({"x": 1}));
    assert_eq!(
        results(&l.gw.steps()[1]),
        vec![("做好了".to_owned(), false)]
    );
}

// FR-loop-5
#[tokio::test]
async fn a_tool_that_fails_gives_the_model_an_error_result_and_the_loop_goes_on() {
    let probe = Probe::new("act", |_| ToolOutput::error("壞掉了"));
    let l = one_call(
        "exec-fail",
        vec![probe],
        Reply::calls(&[("c1", "act", json!({}))]),
    )
    .await;
    assert_eq!(l.bodies("tool.finished").await[0]["outcome"], "failed");
    assert_eq!(results(&l.gw.steps()[1]), vec![("壞掉了".to_owned(), true)]);
    assert_eq!(l.ended().await["reason"], "done");
}

#[tokio::test]
async fn the_detail_a_tool_returns_is_kept_on_its_finished_event() {
    let probe = Probe::new("act", |_| {
        ToolOutput::ok("ok").with_detail(json!({"kind": "diff", "lines": 3}))
    });
    let l = one_call(
        "exec-detail",
        vec![probe],
        Reply::calls(&[("c1", "act", json!({}))]),
    )
    .await;
    assert_eq!(
        l.bodies("tool.finished").await[0]["detail"],
        json!({"kind": "diff", "lines": 3})
    );
}

#[tokio::test]
async fn a_very_long_result_is_clipped_before_it_is_stored_and_sent() {
    let probe = Probe::new("act", |_| ToolOutput::ok("字".repeat(MAX_RESULT_CHARS * 3)));
    let l = one_call(
        "exec-clip",
        vec![probe],
        Reply::calls(&[("c1", "act", json!({}))]),
    )
    .await;
    let text = l.bodies("tool.finished").await[0]["text"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        text.chars().count() < MAX_RESULT_CHARS * 2,
        "{}",
        text.chars().count()
    );
    assert_eq!(results(&l.gw.steps()[1])[0].0, text);
}

#[tokio::test]
async fn a_call_to_a_tool_that_does_not_exist_fails_and_says_which_name() {
    let l = one_call(
        "exec-unknown",
        Vec::new(),
        Reply::calls(&[("c1", "ghost", json!({}))]),
    )
    .await;
    let done = &l.bodies("tool.finished").await[0];
    assert_eq!(
        (done["outcome"].as_str(), done["text"].as_str()),
        (Some("failed"), Some(words::no_such_tool("ghost").as_str()))
    );
    assert_eq!(
        l.kinds()
            .await
            .iter()
            .filter(|k| *k == "tool.started")
            .count(),
        0
    );
    assert_eq!(
        results(&l.gw.steps()[1]),
        vec![(words::no_such_tool("ghost"), true)]
    );
}

#[tokio::test]
async fn arguments_that_are_not_json_are_refused_and_the_tool_does_not_run() {
    let probe = Probe::ok("act");
    let l = one_call(
        "exec-badjson",
        vec![probe.clone()],
        raw_call("c1", "act", "{oops"),
    )
    .await;
    let done = &l.bodies("tool.finished").await[0];
    assert_eq!(
        (done["outcome"].as_str(), done["text"].as_str()),
        (Some("failed"), Some(words::BAD_JSON))
    );
    assert_eq!(probe.count(), 0);
    let call = &l.bodies("tool.call").await[0];
    assert_eq!(
        call["args"],
        json!("{oops"),
        "the step shows the text as it came"
    );
}

// INV-tool-1
#[tokio::test]
async fn several_json_objects_in_one_call_run_nothing_and_the_model_is_told_how_many() {
    let probe = Probe::ok("act");
    let l = one_call(
        "exec-several",
        vec![probe.clone()],
        raw_call("c1", "act", r#"{"a":1}{"b":2}"#),
    )
    .await;
    assert_eq!(probe.count(), 0);
    let f = &l.bodies("tool.finished").await[0];
    assert_eq!(f["outcome"], "failed");
    let text = f["text"].as_str().unwrap();
    assert!(
        text.contains("several_json_objects") && text.contains("\"count\":2"),
        "{text}"
    );
    assert_eq!(
        l.bodies("tool.call").await[0]["args"],
        json!(r#"{"a":1}{"b":2}"#)
    );
}

// INV-tool-1
#[tokio::test]
async fn a_call_that_breaks_its_schema_never_reaches_the_tool() {
    let schema = json!({
        "type": "object",
        "required": ["path"],
        "properties": {
            "path": { "type": "string" },
            "lines": { "type": "integer" },
            "mode": { "type": "string", "enum": ["a", "b"] }
        }
    });
    let cases = [
        json!({ "lines": 2 }),
        json!({ "path": 3 }),
        json!({ "path": "a", "lines": "2" }),
        json!({ "path": "a", "mode": "c" }),
        json!([1]),
    ];
    for (i, args) in cases.iter().enumerate() {
        let probe = Probe::typed("act", schema.clone(), |_| ToolOutput::ok("結果"));
        let l = one_call(
            &format!("exec-schema-{i}"),
            vec![probe.clone()],
            raw_call("c1", "act", &args.to_string()),
        )
        .await;
        assert_eq!(probe.count(), 0, "{args}");
        let f = &l.bodies("tool.finished").await[0];
        assert_eq!(f["outcome"], "failed", "{args}");
        let text = f["text"].as_str().unwrap();
        assert!(text.contains("invalid_arguments"), "{args}: {text}");
    }
}

/// Refuses the tool called `act`, allows the rest.
struct Deny;

impl Gate for Deny {
    fn check<'a>(&'a self, call: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async move {
            if call.tool == "act" {
                Verdict::Deny("not today".into())
            } else {
                Verdict::Allow(Permit::unchecked())
            }
        })
    }
}

#[tokio::test]
async fn a_refused_call_is_denied_and_the_rest_of_the_step_is_cancelled_unrun() {
    let (act, other) = (Probe::ok("act"), Probe::ok("other"));
    let rule = |r: &Request| match results_in(r) {
        0 => Reply::calls(&[("c1", "act", json!({})), ("c2", "other", json!({}))]),
        _ => Reply::text("好"),
    };
    let tools: Vec<Arc<dyn anybot_tools::Tool>> = vec![act.clone(), other.clone()];
    let l = lp("exec-deny", tools, Some(Arc::new(Deny)), rule).await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    let done = l.bodies("tool.finished").await;
    let first = finished(&done, "c1");
    assert_eq!(
        (first["outcome"].as_str(), first["text"].as_str()),
        (Some("denied"), Some(words::denied("not today").as_str()))
    );
    let second = finished(&done, "c2");
    assert_eq!(second["outcome"], "stopped");
    assert_eq!(second["cancelled"], true);
    assert_eq!(second["text"], words::CANCELLED_AFTER_DENY);
    let shown = finished(&l.bodies("tool.call").await, "c2");
    assert_eq!(
        (shown["step"]["id"].as_str(), shown["step"]["kind"].as_str()),
        (Some("c2"), Some("act"))
    );
    assert_eq!((act.count(), other.count()), (0, 0));
    let told = results(&l.gw.steps()[1]);
    assert_eq!(told.len(), 2, "no call is left without a result");
    assert!(told.iter().all(|(_, is_error)| *is_error));
}

#[tokio::test]
async fn the_call_names_the_kind_the_tool_declares() {
    let l = one_call(
        "exec-kind",
        vec![Probe::ok("act")],
        Reply::calls(&[("c1", "act", json!({}))]),
    )
    .await;
    assert!(
        l.bodies("tool.call").await[0].get("kind").is_none(),
        "a tool with no kind adds none"
    );
}

#[tokio::test]
async fn pressing_stop_while_a_tool_runs_ends_the_call_as_stopped_and_drops_the_tool() {
    let slow = Probe::slow("act", Duration::from_secs(60));
    let rule = |_: &Request| Reply::calls(&[("c1", "act", json!({}))]);
    let l = lp("exec-stop", vec![slow.clone()], None, rule).await;
    l.say("c1", "做").await;
    l.wait("tool.started", 1).await;
    l.agent.stop(l.thread);
    l.wait("turn.ended", 1).await;
    let done = &l.bodies("tool.finished").await[0];
    assert_eq!(
        (done["outcome"].as_str(), done["text"].as_str()),
        (Some("stopped"), Some(words::STOPPED))
    );
    assert!(slow.dropped.load(std::sync::atomic::Ordering::SeqCst));
    assert_eq!(l.ended().await["reason"], "stopped");
}

/// Never answers.
struct Silent;

impl Gate for Silent {
    fn check<'a>(&'a self, _: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(pending())
    }
}

// FR-loop-16
#[tokio::test]
async fn pressing_stop_while_the_gate_waits_ends_the_call_before_it_starts() {
    let probe = Probe::ok("act");
    let rule = |_: &Request| Reply::calls(&[("c1", "act", json!({}))]);
    let l = lp(
        "exec-gate-stop",
        vec![probe.clone()],
        Some(Arc::new(Silent)),
        rule,
    )
    .await;
    l.say("c1", "做").await;
    l.wait("tool.call", 1).await;
    l.agent.stop(l.thread);
    l.wait("turn.ended", 1).await;
    assert_eq!(l.bodies("tool.finished").await[0]["outcome"], "stopped");
    assert_eq!(probe.count(), 0);
    assert_eq!(
        l.kinds()
            .await
            .iter()
            .filter(|k| *k == "tool.started")
            .count(),
        0
    );
}

#[tokio::test]
async fn a_message_sent_during_a_step_is_read_as_one_of_the_user_and_given_to_the_model() {
    let slow = Probe::slow("act", Duration::from_millis(600));
    let rule = |r: &Request| match results_in(r) {
        0 => Reply::calls(&[("c1", "act", json!({}))]),
        _ => Reply::text("好"),
    };
    let l = lp("exec-interject", vec![slow], None, rule).await;
    l.say("c1", "做").await;
    l.wait("tool.started", 1).await;
    l.agent
        .send(
            l.thread,
            "c2".into(),
            "等一下，改藍色".into(),
            SendMode::Now,
        )
        .await
        .unwrap();
    l.wait("turn.ended", 1).await;
    let said = l.bodies("chat.user").await;
    let mine = said.iter().find(|b| b["interjected"] == true).unwrap();
    assert_eq!(mine["text"], "等一下，改藍色");
    assert!(mine["from_queue"].is_u64());
    assert_eq!(l.bodies("interject.promoted").await.len(), 1);
    let steps = l.gw.steps();
    let last_user = steps[1].messages.last().unwrap().text_joined();
    assert!(
        last_user.contains(&words::interjected("等一下，改藍色")),
        "{last_user}"
    );
}
