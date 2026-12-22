//! Tests of the loop: tool calls, the gate, interjections, stopping.

use std::sync::Arc;
use std::time::Duration;

use serde_json::json;

use crate::SendMode;
use crate::projection::{Item, Status};
use crate::test_support::lp::lp;
use crate::test_support::scripted::{Probe, Reply, all_text, results_in};
use anybot_provider::{Part, Role};
use anybot_tools::{BoxFuture, Gate, GateCall, Verdict};

/// Asks for `tool` once, then answers.
fn once(tool: &'static str) -> impl Fn(&anybot_provider::Request) -> Reply + Send + Sync {
    move |r| {
        if results_in(r) == 0 {
            Reply::calls(&[("c1", tool, json!({ "a": 1 }))])
        } else {
            Reply::text("做完了")
        }
    }
}

#[tokio::test]
async fn a_tool_call_runs_and_its_result_goes_back() {
    let probe = Probe::ok("look");
    let l = lp("loop-basic", vec![probe.clone()], None, once("look")).await;
    l.say("c1", "看一下").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(probe.count(), 1);
    assert_eq!(probe.args_seen.lock().unwrap()[0], json!({ "a": 1 }));
    let k = l.kinds().await;
    let at = |name: &str| k.iter().position(|x| x == name).unwrap();
    assert!(at("step.model") < at("tool.call"));
    assert!(at("tool.call") < at("tool.started") && at("tool.started") < at("tool.finished"));
    assert!(at("tool.finished") < at("text.done"));
    let steps = l.gw.steps();
    assert_eq!(steps.len(), 2);
    let last = steps[1].messages.last().unwrap();
    assert_eq!(last.role, Role::User);
    assert!(
        matches!(&last.content[0], Part::ToolResult { id, content, is_error: false } if id == "c1" && content == "結果")
    );
    // the final answer is the last step's words
    let page = l.agent.messages(l.thread, None, 50).await.unwrap();
    assert!(
        matches!(&page.items[1], Item::Bot { text, status: Status::Done, looped, .. }
        if text == "做完了" && looped.steps.len() == 1 && looped.steps[0].state == "done")
    );
}

// INV-ctx-7: a level that moves throws the cached conversation away
#[tokio::test]
async fn the_thinking_level_is_the_same_at_every_step_and_in_the_next_turn() {
    let l = lp(
        "loop-think",
        vec![Probe::ok("look")],
        None,
        |r| match results_in(r) {
            n if n < 3 => Reply::calls(&[("c", "look", json!({ "n": n }))]),
            _ => Reply::text("做完了"),
        },
    )
    .await;
    for (i, said) in ["看一下", "謝謝"].iter().enumerate() {
        l.say(&format!("m{i}"), said).await;
        l.wait("turn.ended", i + 1).await;
        l.idle().await;
    }
    let levels: Vec<_> = l.gw.steps().iter().map(|r| r.thinking).collect();
    assert!(levels.len() >= 5, "{levels:?}");
    assert!(levels.iter().all(|t| *t == levels[0]), "{levels:?}");
}

// FR-loop-1
#[tokio::test]
async fn the_prompt_has_instructions_then_conversation_with_the_date_then_tools() {
    let l = lp("loop-order", vec![Probe::ok("look")], None, |_| {
        Reply::text("好")
    })
    .await;
    l.say("c1", "嗨").await;
    l.wait("turn.ended", 1).await;
    let r = &l.gw.steps()[0];
    let system = all_text(r, Role::System);
    let (i, d) = (
        system.find("你是測試").unwrap(),
        system.find("【顯示方式】").unwrap(),
    );
    assert!(i < d);
    // the date goes with the first user message, so the system message
    // never changes and can be cached (#293)
    assert!(!system.contains("【環境】"));
    assert_eq!(r.messages[0].role, Role::System);
    let user = all_text(r, Role::User);
    assert!(
        user.starts_with("【環境】今天的日期是 ") && user.ends_with("嗨"),
        "{user}"
    );
    assert_eq!(
        r.tools.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
        ["look"]
    );
}

// FR-set-14
/// The Bot's "today" is the date in the zone picked in the settings, and says which zone.
#[tokio::test]
async fn the_date_in_the_prompt_is_in_the_zone_picked() {
    let l = lp("loop-zone", Vec::new(), None, |_| Reply::text("好")).await;
    l.db.set_setting(
        anybot_tools::TIMEZONE,
        anybot_store::Target::System,
        serde_json::json!("Pacific/Kiritimati"),
        "t",
    )
    .await
    .unwrap();
    l.say("c1", "今天幾號").await;
    l.wait("turn.ended", 1).await;
    let user = all_text(&l.gw.steps()[0], Role::User);
    let kiri = anybot_core::Zone::named("Pacific/Kiritimati").unwrap();
    let today = kiri.date(now_ms());
    assert!(
        user.starts_with(&format!(
            "【環境】今天的日期是 {today}（Pacific/Kiritimati）"
        )),
        "{user}"
    );
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap())
        .unwrap()
}

// FR-loop-2
#[tokio::test]
async fn only_the_tools_the_bot_may_use_are_offered() {
    let tools: Vec<Arc<dyn anybot_tools::Tool>> =
        vec![Probe::ok("free"), Probe::in_category("read_file", "files")];
    let l = lp("loop-offer", tools, None, |_| Reply::text("好")).await;
    l.say("c1", "嗨").await;
    l.wait("turn.ended", 1).await;
    let names: Vec<String> = l.gw.steps()[0]
        .tools
        .iter()
        .map(|t| t.name.clone())
        .collect();
    assert_eq!(names, ["free"]);
    l.set("bot.tools.files", json!(true)).await;
    l.say("c2", "再來").await;
    l.wait("turn.ended", 2).await;
    assert_eq!(l.gw.steps().last().unwrap().tools.len(), 2);
}

// NFR-chat-9, FR-loop-3
#[tokio::test]
async fn every_step_stores_its_whole_prompt() {
    let l = lp("loop-prompt", vec![Probe::ok("look")], None, once("look")).await;
    l.say("c1", "看一下").await;
    l.wait("turn.ended", 1).await;
    let prompts =
        l.db.thread_events_of_kind(l.thread, "step.prompt", 0, u64::MAX)
            .await
            .unwrap();
    assert_eq!(prompts.len(), 2);
    let body: serde_json::Value = serde_json::from_str(&prompts[1].data.body).unwrap();
    assert_eq!(prompts[1].data.step, Some(2));
    assert_eq!(body["tools"], json!(["look"]));
    // the second prompt was stored as what was added, and reads back whole
    assert!(body["after"].is_object() && body["messages"].as_array().unwrap().len() == 2);
    let turn = prompts[1].data.turn_id.unwrap();
    let again = l.agent.step_prompt(l.thread, turn, 2).await.unwrap();
    let sent = &l.gw.steps()[1].messages;
    assert_eq!(again.len(), sent.len());
    assert!(again.last().unwrap().to_string().contains("結果"));
    assert_eq!(
        l.agent.step_prompt(l.thread, turn, 1).await.unwrap().len(),
        2
    );
    // the prompts stay out of the chat's own reading
    assert!(!l.kinds().await.contains(&"step.prompt".to_owned()));
}

pub(super) struct Order(pub(super) std::sync::Mutex<Vec<String>>);

impl Gate for Order {
    fn check<'a>(&'a self, c: &'a GateCall) -> BoxFuture<'a, Verdict> {
        self.0.lock().unwrap().push(c.call_id.clone());
        let deny = c.tool == "bad";
        Box::pin(async move {
            if deny {
                Verdict::Deny("不可以".into())
            } else {
                Verdict::Allow(anybot_tools::Permit::unchecked())
            }
        })
    }
}

// FR-loop-4
#[tokio::test]
async fn several_calls_pass_the_gate_in_order_and_run_side_by_side() {
    let (a, b) = (Probe::slow("a", Duration::from_millis(60)), Probe::ok("b"));
    let gate = Arc::new(Order(Default::default()));
    let rule = |r: &anybot_provider::Request| {
        if results_in(r) == 0 {
            Reply::calls(&[("x1", "a", json!({})), ("x2", "b", json!({}))])
        } else {
            Reply::text("好")
        }
    };
    let l = lp(
        "loop-seq",
        vec![a.clone(), b.clone()],
        Some(gate.clone()),
        rule,
    )
    .await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(*gate.0.lock().unwrap(), ["x1", "x2"]);
    // the quick one did not wait for the slow one
    let finished = l.bodies("tool.finished").await;
    assert_eq!(finished[0]["id"], "x2");
    assert_eq!(finished[1]["id"], "x1");
    // both results reach the model in one message, in the order asked for
    let m = l.gw.steps()[1].messages.last().unwrap().clone();
    assert_eq!(m.content.len(), 2);
    assert!(matches!(&m.content[0], Part::ToolResult { id, .. } if id == "x1"));
}

// FR-loop-5
#[tokio::test]
async fn a_denied_or_failed_tool_goes_to_the_model_and_the_turn_goes_on() {
    let bad = Probe::ok("bad");
    let broken = Probe::new("broken", |_| anybot_tools::ToolOutput::error("壞了"));
    let gate = Arc::new(Order(Default::default()));
    let rule = |r: &anybot_provider::Request| match results_in(r) {
        0 => Reply::calls(&[("x1", "bad", json!({}))]),
        1 => Reply::calls(&[("x2", "broken", json!({})), ("x3", "ghost", json!({}))]),
        _ => Reply::text("換個方法做完了"),
    };
    let l = lp("loop-fail", vec![bad.clone(), broken], Some(gate), rule).await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(bad.count(), 0, "a denied tool is not run");
    let f = l.bodies("tool.finished").await;
    assert_eq!(f[0]["outcome"], "denied");
    assert!(f[0]["text"].as_str().unwrap().contains("不可以"));
    // the two of the second step run side by side: either may end first
    let of = |id: &str| f.iter().find(|b| b["id"] == id).unwrap().clone();
    assert_eq!(of("x2")["outcome"], "failed");
    assert_eq!(of("x3")["outcome"], "failed");
    assert!(of("x3")["text"].as_str().unwrap().contains("沒有這個工具"));
    assert_eq!(l.ended().await["reason"], "done");
    let last = l.gw.steps().pop().unwrap();
    assert_eq!(results_in(&last), 3);
}

struct Hider;

impl Gate for Hider {
    fn check<'a>(&'a self, _c: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async { Verdict::Allow(anybot_tools::Permit::unchecked()) })
    }
    fn hides(&self, _bot: i64, tool: &str) -> bool {
        tool == "secret"
    }
}

// FR-loop-2
#[tokio::test]
async fn a_tool_the_gate_always_blocks_is_not_shown_to_the_model() {
    let tools: Vec<Arc<dyn anybot_tools::Tool>> = vec![Probe::ok("secret"), Probe::ok("open")];
    let l = lp("loop-hide", tools, Some(Arc::new(Hider)), |_| {
        Reply::text("好")
    })
    .await;
    l.say("c1", "嗨").await;
    l.wait("turn.ended", 1).await;
    let names: Vec<String> = l.gw.steps()[0]
        .tools
        .iter()
        .map(|t| t.name.clone())
        .collect();
    assert_eq!(names, ["open"]);
}

// FR-loop-10
#[tokio::test]
async fn saying_i_will_do_it_does_not_start_a_reminder() {
    let l = lp("loop-nudge", vec![Probe::ok("look")], None, |_| {
        Reply::text("我來處理")
    })
    .await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(
        l.gw.steps().len(),
        1,
        "no hidden reminder, no progress check"
    );
}

// FR-chat-14, FR-loop-6
#[tokio::test]
async fn an_interjection_is_read_at_the_next_step_and_the_running_tool_is_not_cut() {
    let slow = Probe::slow("slow", Duration::from_millis(300));
    let rule = |r: &anybot_provider::Request| match results_in(r) {
        0 => Reply::calls(&[("x1", "slow", json!({}))]),
        _ => Reply::text("好"),
    };
    let l = lp("loop-interject", vec![slow.clone()], None, rule).await;
    l.say("c1", "做").await;
    l.wait("tool.started", 1).await;
    l.agent
        .send(
            l.thread,
            "c2".into(),
            "等等，改成藍色".into(),
            SendMode::Now,
        )
        .await
        .unwrap();
    l.wait("turn.ended", 1).await;
    assert_eq!(l.bodies("tool.finished").await[0]["outcome"], "done");
    assert_eq!(l.ended().await["reason"], "done");
    let second = l.gw.steps()[1].clone();
    assert!(all_text(&second, Role::User).contains("改成藍色"));
    assert_eq!(l.gw.steps().len(), 2, "no restart of the turn");
    // it became a message of the chat, and the queue is empty
    let page = l.agent.messages(l.thread, None, 50).await.unwrap();
    assert!(page.queue.is_empty());
    assert!(
        page.items
            .iter()
            .any(|i| matches!(i, Item::User { text, .. } if text.contains("改成藍色")))
    );
}

// FR-chat-14, FR-loop-7
#[tokio::test]
async fn a_queued_message_waits_for_the_end_of_the_turn() {
    let slow = Probe::slow("slow", Duration::from_millis(200));
    let rule = |r: &anybot_provider::Request| match (
        results_in(r),
        all_text(r, Role::User).contains("第二"),
    ) {
        (0, false) => Reply::calls(&[("x1", "slow", json!({}))]),
        _ => Reply::text("好"),
    };
    let l = lp("loop-queue", vec![slow], None, rule).await;
    l.say("c1", "第一").await;
    l.wait("tool.started", 1).await;
    l.say("c2", "第二").await;
    l.wait("turn.ended", 2).await;
    let first_turn_steps =
        l.gw.steps()
            .iter()
            .filter(|r| !all_text(r, Role::User).contains("第二"))
            .count();
    assert_eq!(
        first_turn_steps, 2,
        "the queued message was not read in turn one"
    );
}

// FR-chat-15, FR-loop-16
#[tokio::test]
async fn stop_ends_the_running_tool_and_the_turn() {
    let slow = Probe::slow("slow", Duration::from_secs(30));
    let rule = |_: &anybot_provider::Request| Reply::calls(&[("x1", "slow", json!({}))]);
    let l = lp("loop-stop", vec![slow.clone()], None, rule).await;
    l.say("c1", "做").await;
    l.wait("tool.started", 1).await;
    assert!(l.agent.stop(l.thread));
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "stopped");
    assert_eq!(l.bodies("tool.finished").await[0]["outcome"], "stopped");
    // the tool's future is dropped as the turn winds down, which can land just after turn.ended under load
    let dropped = tokio::time::timeout(Duration::from_secs(5), async {
        while !slow.dropped.load(std::sync::atomic::Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert!(dropped.is_ok(), "the tool's work was cancelled");
    let page = l.agent.messages(l.thread, None, 50).await.unwrap();
    assert!(
        matches!(&page.items[1], Item::Bot { status: Status::Stopped, looped, .. } if looped.steps[0].state == "stopped")
    );
}

#[tokio::test]
async fn stop_while_the_gate_waits_ends_the_turn() {
    struct Wait;
    impl Gate for Wait {
        fn check<'a>(&'a self, _c: &'a GateCall) -> BoxFuture<'a, Verdict> {
            Box::pin(async {
                tokio::time::sleep(Duration::from_secs(60)).await;
                Verdict::Allow(anybot_tools::Permit::unchecked())
            })
        }
    }
    let probe = Probe::ok("look");
    let l = lp(
        "loop-gate-stop",
        vec![probe.clone()],
        Some(Arc::new(Wait)),
        once("look"),
    )
    .await;
    l.say("c1", "做").await;
    l.wait("tool.call", 1).await;
    let page = l.agent.messages(l.thread, None, 50).await.unwrap();
    assert!(
        matches!(&page.items[1], Item::Bot { looped, .. } if looped.steps[0].state == "waiting")
    );
    l.agent.stop(l.thread);
    l.wait("turn.ended", 1).await;
    assert_eq!(probe.count(), 0);
}
