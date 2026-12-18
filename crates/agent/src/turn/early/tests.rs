//! A call started while the model is still writing it: when it starts, what the events say, and how it ends.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anybot_provider::{ErrorKind, Part, Request, Role};
use anybot_tools::test_support::AllowAll;
use anybot_tools::{BoxFuture, Gate, GateCall, Tool, ToolContext, ToolOutput, Toolbox, Verdict};
use proptest::prelude::*;
use serde_json::{Value, json};

use crate::SendMode;
use crate::test_support::{Fake, Step, build, wait_for};

/// A tool called `t` that takes the `steps` of a batch one by one when it is given them, and says what it did.
pub(super) struct Batch {
    pub(super) did: Mutex<Vec<i64>>,
    pub(super) live: AtomicBool,
    pub(super) live_runs: std::sync::atomic::AtomicUsize,
}

impl Tool for Batch {
    fn name(&self) -> &str {
        "t"
    }
    fn description(&self) -> &str {
        "test"
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "action": { "type": "string" },
                "steps": { "type": "array", "items": { "type": "object" } },
            },
            "required": ["action"],
        })
    }
    fn items_field(&self, args: &Value) -> Option<&'static str> {
        (args["action"] == "batch").then_some("steps")
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            let take = |item: &Value| {
                self.did
                    .lock()
                    .unwrap()
                    .push(item["n"].as_i64().unwrap_or(-1));
            };
            match &ctx.more {
                Some(more) => {
                    self.live.store(true, Ordering::SeqCst);
                    self.live_runs.fetch_add(1, Ordering::SeqCst);
                    while let Some(item) = more.next().await {
                        take(&item);
                    }
                }
                None => {
                    for item in args["steps"].as_array().into_iter().flatten() {
                        take(item);
                    }
                }
            }
            let did: Vec<String> = self
                .did
                .lock()
                .unwrap()
                .iter()
                .map(i64::to_string)
                .collect();
            ToolOutput::ok(format!("did {}", did.join(",")))
        })
    }
}

struct Deny;

impl Gate for Deny {
    fn check<'a>(&'a self, _call: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async { Verdict::Deny("no".into()) })
    }
}

/// The tool `t` can go to another machine; what runs there says so.
struct Hands;

impl anybot_tools::Machines for Hands {
    fn remote(&self, tool: &str) -> bool {
        tool == "t"
    }
    fn run<'a>(
        &'a self,
        _machine: i64,
        _tool: &'a str,
        _args: Value,
        _ctx: ToolContext,
    ) -> BoxFuture<'a, ToolOutput> {
        Box::pin(async { ToolOutput::ok("ran there") })
    }
}

pub(super) struct World {
    pub(super) fake: Arc<Fake>,
    pub(super) tool: Arc<Batch>,
    pub(super) db: anybot_store::Db,
    pub(super) agent: crate::Agent,
    pub(super) thread: i64,
}

pub(super) async fn world(name: &str, gate: Option<Arc<dyn Gate>>) -> World {
    world_with(name, gate, false).await
}

/// `hands`: the tool can go to another machine and this Bot has one.
pub(super) async fn world_with(name: &str, gate: Option<Arc<dyn Gate>>, hands: bool) -> World {
    let fake = Arc::new(Fake::default());
    let tool = Arc::new(Batch {
        did: Mutex::new(Vec::new()),
        live: AtomicBool::new(false),
        live_runs: std::sync::atomic::AtomicUsize::new(0),
    });
    let mut tb = Toolbox::empty().with_gate(gate.unwrap_or_else(|| Arc::new(AllowAll)));
    tb.register(tool.clone());
    if hands {
        tb = tb.with_machines(Arc::new(Hands));
    }
    let (db, agent, _bot, thread) = build(name, 1, fake.clone(), tb).await;
    if hands {
        db.add_machine("手".into(), "k".into(), "f".into(), "{}".into(), "1".into())
            .await
            .unwrap();
    }
    World {
        fake,
        tool,
        db,
        agent,
        thread,
    }
}

impl World {
    pub(super) async fn say(&self) {
        self.agent
            .send(self.thread, "m1".into(), "做".into(), SendMode::Queue)
            .await
            .unwrap();
    }

    pub(super) async fn events(&self, kind: &str) -> Vec<Value> {
        let all = self.db.thread_history(self.thread).await.unwrap();
        all.iter()
            .filter(|e| e.data.kind == kind)
            .map(|e| serde_json::from_str(&e.data.body).unwrap())
            .collect()
    }

    /// The kinds of the events of the call and its step, in order.
    pub(super) async fn order(&self) -> Vec<String> {
        let all = self.db.thread_history(self.thread).await.unwrap();
        all.into_iter()
            .map(|e| e.data.kind)
            .filter(|k| {
                matches!(
                    k.as_str(),
                    "tool.call" | "tool.started" | "step.model" | "tool.finished"
                )
            })
            .collect()
    }

    pub(super) async fn wait_did(&self, n: usize) {
        for _ in 0..500 {
            if self.tool.did.lock().unwrap().len() >= n {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        unreachable!("the tool did not get {n} items");
    }

    pub(super) async fn ended(&self) {
        wait_for(&self.db, self.thread, "turn.ended", 1).await;
    }

    /// What the model was sent after its call: the call and its result, as written.
    pub(super) fn replayed(&self) -> String {
        let calls = self.fake.calls();
        let last = &calls.last().unwrap().1;
        format!("{:?}", &last.messages[last.messages.len() - 2..])
    }
}

pub(super) fn pieces(texts: &[&str]) -> Vec<Step> {
    texts
        .iter()
        .map(|t| Step::ArgsText((*t).to_owned()))
        .collect()
}

pub(super) const HEAD: &str = r#"{"action":"batch","steps":[{"n":1},"#;
pub(super) const TAIL: &str = r#"{"n":2}]}"#;
pub(super) const FULL: &str = r#"{"action":"batch","steps":[{"n":1},{"n":2}]}"#;

pub(super) fn then_answer() -> Vec<Step> {
    vec![Step::Text("好"), Step::Done]
}

// INV-early-2
// INV-early-3
#[tokio::test]
async fn the_first_step_is_done_before_the_call_is_written_and_the_result_comes_after_its_step() {
    let w = world("early-start", None).await;
    let gate = Arc::new(tokio::sync::Notify::new());
    let mut first = pieces(&[HEAD]);
    first.push(Step::Gate(gate.clone()));
    first.extend(pieces(&[TAIL]));
    first.extend([Step::Call(FULL.into()), Step::Done]);
    w.fake.script_then(1, vec![first, then_answer()]);
    w.say().await;
    w.wait_did(1).await;
    // the model has not finished writing the call: no step yet, but the call has begun
    assert!(w.events("step.model").await.is_empty());
    assert_eq!(w.events("tool.started").await.len(), 1);
    gate.notify_one();
    w.ended().await;
    assert_eq!(
        w.order().await,
        ["tool.call", "tool.started", "step.model", "tool.finished"]
    );
    assert_eq!(w.events("tool.call").await[0]["partial"], true);
    let done = &w.events("tool.finished").await[0];
    assert_eq!(
        (done["outcome"].as_str(), done["text"].as_str()),
        (Some("done"), Some("did 1,2"))
    );
    assert!(w.tool.live.load(Ordering::SeqCst));
}

// INV-early-5
#[tokio::test]
async fn without_pieces_the_call_runs_as_before_and_the_model_reads_the_same() {
    let early = world("early-same-a", None).await;
    let mut first = pieces(&[HEAD, TAIL]);
    first.extend([Step::Call(FULL.into()), Step::Done]);
    early.fake.script_then(1, vec![first, then_answer()]);
    early.say().await;
    early.ended().await;

    let plain = world("early-same-b", None).await;
    plain.fake.script_then(
        1,
        vec![vec![Step::Call(FULL.into()), Step::Done], then_answer()],
    );
    plain.say().await;
    plain.ended().await;

    assert!(early.tool.live.load(Ordering::SeqCst));
    assert!(!plain.tool.live.load(Ordering::SeqCst));
    assert_eq!(early.replayed(), plain.replayed());
    assert_eq!(
        plain.order().await,
        ["step.model", "tool.call", "tool.started", "tool.finished"]
    );
    assert_eq!(plain.events("tool.call").await[0].get("partial"), None);
}

#[tokio::test]
async fn a_batch_of_one_step_is_not_started_early() {
    let w = world("early-one", None).await;
    let one = r#"{"action":"batch","steps":[{"n":1}]}"#;
    let mut first = pieces(&[r#"{"action":"batch","steps":[{"n":1}"#, "]}"]);
    first.extend([Step::Call(one.into()), Step::Done]);
    w.fake.script_then(1, vec![first, then_answer()]);
    w.say().await;
    w.ended().await;
    assert!(!w.tool.live.load(Ordering::SeqCst));
    assert_eq!(w.events("tool.call").await.len(), 1);
}

#[tokio::test]
async fn a_call_the_gate_refuses_is_not_started_early_and_is_refused_when_complete() {
    let w = world("early-deny", Some(Arc::new(Deny))).await;
    let mut first = pieces(&[HEAD, TAIL]);
    first.extend([Step::Call(FULL.into()), Step::Done]);
    w.fake.script_then(1, vec![first, then_answer()]);
    w.say().await;
    w.ended().await;
    assert!(w.tool.did.lock().unwrap().is_empty());
    assert_eq!(w.events("tool.finished").await[0]["outcome"], "denied");
    assert_eq!(w.events("tool.call").await.len(), 1);
}

#[tokio::test]
async fn what_was_written_in_the_end_not_being_what_was_done_stops_the_call_with_what_was_done() {
    let w = world("early-mismatch", None).await;
    let other = r#"{"action":"batch","steps":[{"n":1},{"n":9}]}"#;
    let mut first = pieces(&[HEAD, TAIL]);
    first.extend([Step::Call(other.into()), Step::Done]);
    w.fake.script_then(1, vec![first, then_answer()]);
    w.say().await;
    w.ended().await;
    let done = &w.events("tool.finished").await[0];
    assert_eq!(done["outcome"], "failed");
    let text = done["text"].as_str().unwrap();
    assert!(
        text.starts_with("did 1,2") && text.contains(crate::words::EARLY_MISMATCH),
        "{text}"
    );
}

// INV-early-4
#[tokio::test]
async fn a_stop_in_the_middle_records_the_steps_done_once_and_after_their_step() {
    let w = world("early-stop", None).await;
    let mut first = pieces(&[HEAD]);
    first.push(Step::Hang);
    w.fake.script_then(1, vec![first]);
    w.say().await;
    w.wait_did(1).await;
    assert!(w.agent.stop(w.thread));
    w.ended().await;
    assert_eq!(
        w.order().await,
        ["tool.call", "tool.started", "step.model", "tool.finished"]
    );
    let step = &w.events("step.model").await[0];
    assert_eq!(
        step["calls"][0]["args"],
        json!({"action": "batch", "steps": [{"n": 1}]})
    );
    let done = &w.events("tool.finished").await[0];
    assert_eq!(
        (done["outcome"].as_str(), done["text"].as_str()),
        (Some("stopped"), Some("did 1"))
    );
    assert_eq!(*w.tool.did.lock().unwrap(), [1]);
}

// INV-early-4
#[tokio::test]
async fn a_connection_that_breaks_in_the_middle_records_the_steps_done_once() {
    let w = world("early-broke", None).await;
    let mut first = pieces(&[HEAD]);
    first.push(Step::Fail(ErrorKind::Unreachable));
    w.fake.script_then(1, vec![first]);
    w.say().await;
    w.ended().await;
    assert_eq!(
        w.order().await,
        ["tool.call", "tool.started", "step.model", "tool.finished"]
    );
    assert_eq!(w.events("tool.finished").await[0]["text"], "did 1");
    assert_eq!(w.events("turn.ended").await[0]["reason"], "failed");
    assert_eq!(w.fake.calls().len(), 1);
}

// INV-early-4
#[tokio::test]
async fn an_answer_cut_at_the_output_limit_gives_the_steps_done_as_the_result_and_goes_on() {
    let w = world("early-cut", None).await;
    let mut first = pieces(&[HEAD, TAIL]);
    first.push(Step::Length);
    w.fake.script_then(1, vec![first, then_answer()]);
    w.say().await;
    w.ended().await;
    assert_eq!(
        w.order().await,
        ["tool.call", "tool.started", "step.model", "tool.finished"]
    );
    let text = w.events("tool.finished").await[0]["text"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        text.starts_with("did 1,2") && text.contains(crate::words::EARLY_MISMATCH),
        "{text}"
    );
    // the model read the call as it was done, then the result
    let calls = w.fake.calls();
    let last: &Request = &calls.last().unwrap().1;
    assert!(last.messages.iter().any(|m| m.role == Role::Assistant
        && m.content.iter().any(
            |p| matches!(p, Part::ToolUse { args_json, .. } if args_json.contains(r#""n":2"#))
        )));
    assert_eq!(*w.tool.did.lock().unwrap(), [1, 2]);
}

// INV-early-3
#[tokio::test]
async fn a_call_that_may_be_the_one_just_made_again_is_not_started_early() {
    let w = world("early-repeat", None).await;
    let call = |extra: &'static str| {
        let mut v = pieces(&[HEAD, extra]);
        v.extend([Step::Call(FULL.into()), Step::Done]);
        v
    };
    w.fake
        .script_then(1, vec![call(TAIL), call(TAIL), then_answer()]);
    w.say().await;
    w.ended().await;
    assert_eq!(w.tool.live_runs.load(Ordering::SeqCst), 1);
    assert_eq!(w.events("tool.finished").await.len(), 2);
    assert_eq!(w.events("tool.call").await.len(), 2);
}

// INV-early-4
#[tokio::test]
async fn a_restart_after_a_step_began_early_tells_the_model_it_may_have_run_and_runs_nothing_again()
{
    let reference = world("early-crash-ref", None).await;
    let mut first = pieces(&[HEAD, TAIL]);
    first.extend([Step::Call(FULL.into()), Step::Done]);
    reference.fake.script_then(1, vec![first, then_answer()]);
    reference.say().await;
    reference.ended().await;
    let log: Vec<_> = reference
        .db
        .read_since(0, 10_000)
        .await
        .unwrap()
        .into_iter()
        .filter(|e| e.data.thread_id == Some(reference.thread))
        .map(|e| e.data)
        .collect();
    let at = |kind: &str| log.iter().position(|e| e.kind == kind).unwrap();
    let (started, finished) = (at("tool.started"), at("tool.finished"));
    let mut resumed = 0;
    for cut in started + 1..=finished {
        let w = world(&format!("early-crash-{cut}"), None).await;
        for e in &log[..cut] {
            w.db.append(e.clone()).await.unwrap();
        }
        if w.agent.resume(w.thread).await.is_err() {
            continue;
        }
        resumed += 1;
        wait_for(&w.db, w.thread, "turn.ended", 2).await;
        assert!(
            w.tool.did.lock().unwrap().is_empty(),
            "cut {cut}: ran again"
        );
        let calls = w.fake.calls();
        let seen = format!("{:?}", calls.last().unwrap().1.messages);
        assert!(seen.contains("可能已經執行過"), "cut {cut}: {seen}");
    }
    assert!(resumed >= 1);
}

/// The call text cut into pieces at these places.
fn cut(at: &[usize]) -> Vec<Step> {
    let mut at: Vec<usize> = at.iter().map(|a| a % (FULL.len() - 1) + 1).collect();
    at.sort_unstable();
    at.dedup();
    let (mut out, mut from) = (Vec::new(), 0);
    for a in at.into_iter().chain([FULL.len()]) {
        out.push(Step::ArgsText(FULL[from..a].to_owned()));
        from = a;
    }
    out
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(10))]

    // INV-early-2
    #[test]
    fn however_the_call_is_cut_into_pieces_the_steps_done_and_the_result_are_the_same(
        at in prop::collection::vec(0usize..200, 0..6)
    ) {
        let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let w = world("early-cuts", None).await;
            let mut first = cut(&at);
            first.extend([Step::Call(FULL.into()), Step::Done]);
            w.fake.script_then(1, vec![first, then_answer()]);
            w.say().await;
            w.ended().await;
            assert_eq!(*w.tool.did.lock().unwrap(), [1, 2]);
            assert_eq!(w.events("tool.finished").await.len(), 1);
            assert_eq!(w.events("tool.finished").await[0]["text"], "did 1,2");
            let order = w.order().await;
            let (call, model) = (
                order.iter().position(|k| k == "step.model").unwrap(),
                order.iter().position(|k| k == "tool.finished").unwrap(),
            );
            assert!(call < model);
        });
    }
}
