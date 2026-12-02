//! Tests of crashes (the server killed between any two events), of two Bots
//! running side by side, and of how long the loop itself takes.

use std::sync::Arc;
use std::time::{Duration, Instant};

use anybot_provider::{Request, Role};
use anybot_store::NewEvent;
use serde_json::json;

use crate::projection::{Item, Status};
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Probe, Reply, all_text, results_in};
use anybot_tools::{Tool, ToolOutput};

/// Two steps of tools, then the answer; what to do is read from the results.
fn two_tools(r: &Request) -> Reply {
    match results_in(r) {
        0 => Reply::calls(&[("x1", "a", json!({}))]),
        1 => Reply::calls(&[("x2", "b", json!({}))]),
        _ => Reply::text("全做完了"),
    }
}

fn fakes() -> (Arc<Probe>, Arc<Probe>, Vec<Arc<dyn Tool>>) {
    let (a, b) = (Probe::ok("a"), Probe::ok("b"));
    (a.clone(), b.clone(), vec![a, b])
}

/// Every event of the thread as it was stored, deltas and prompts too.
async fn raw_events(l: &L) -> Vec<NewEvent> {
    l.db.read_since(0, 10_000)
        .await
        .unwrap()
        .into_iter()
        .filter(|e| e.data.thread_id == Some(l.thread))
        .map(|e| e.data)
        .collect()
}

// FR-loop-17, NFR-loop-3, FR-act-2
#[tokio::test]
async fn a_crash_between_any_two_events_never_runs_a_finished_tool_again() {
    let (a, b, tools) = fakes();
    let reference = lp("crash-ref", tools, None, two_tools).await;
    reference.say("c1", "做").await;
    reference.wait("turn.ended", 1).await;
    assert_eq!((a.count(), b.count()), (1, 1));
    let log = raw_events(&reference).await;
    let finished_at: Vec<(usize, &str)> = log
        .iter()
        .enumerate()
        .filter(|(_, e)| e.kind == "tool.finished")
        .map(|(i, e)| (i, if e.body.contains("\"x1\"") { "a" } else { "b" }))
        .collect();
    let mut resumed = 0;
    for cut in 1..log.len() {
        let (a2, b2, tools) = fakes();
        let l = lp(&format!("crash-{cut}"), tools, None, two_tools).await;
        for e in &log[..cut] {
            l.db.append(e.clone()).await.unwrap();
        }
        // the restart: the open turn is closed, and the user presses 繼續
        if l.agent.resume(l.thread).await.is_err() {
            continue;
        }
        resumed += 1;
        l.wait("turn.ended", 2).await;
        for (i, tool) in &finished_at {
            if *i < cut {
                let n = if *tool == "a" { a2.count() } else { b2.count() };
                assert_eq!(
                    n, 0,
                    "tool {tool} finished before the cut at {cut} and ran again"
                );
            }
        }
    }
    assert!(resumed >= 8, "only {resumed} cuts could be resumed");
}

// FR-chat-21, FR-loop-18
#[tokio::test]
async fn an_interrupted_turn_lists_the_half_done_tool_and_tells_the_model() {
    let (_a, b, tools) = fakes();
    let reference = lp("resume-ref", fakes().2, None, two_tools).await;
    reference.say("c1", "做").await;
    reference.wait("turn.ended", 1).await;
    let log = raw_events(&reference).await;
    // cut right after the second tool started
    let cut = log.iter().rposition(|e| e.kind == "tool.started").unwrap() + 1;
    let l = lp("resume-cut", tools, None, two_tools).await;
    for e in &log[..cut] {
        l.db.append(e.clone()).await.unwrap();
    }
    let opened = l.agent.open_thread(l.bot, None).await.unwrap().unwrap();
    assert_eq!(opened.id, l.thread);
    let page = l.agent.messages(l.thread, None, 50).await.unwrap();
    let Item::Bot { status, looped, .. } = &page.items[1] else {
        panic!("no turn");
    };
    assert_eq!(*status, Status::Interrupted);
    assert_eq!(
        (
            looped.resume[0].name.as_str(),
            looped.resume[0].state.as_str()
        ),
        ("b", "maybe")
    );
    l.agent.resume(l.thread).await.unwrap();
    l.wait("turn.ended", 2).await;
    assert_eq!(b.count(), 0, "the half-done tool is not run for the model");
    let asked = l.gw.steps().pop().unwrap();
    let told = asked.messages.iter().flat_map(|m| &m.content).any(|p| {
        matches!(p, anybot_provider::Part::ToolResult { content, .. } if content.contains("可能已經執行過"))
    });
    assert!(told);
    assert_eq!(l.ended().await["reason"], "done");
}

// FR-chat-21
#[tokio::test]
async fn resume_only_works_on_an_interrupted_turn() {
    let l = lp("resume-no", vec![], None, |_| Reply::text("好")).await;
    l.say("c1", "嗨").await;
    l.wait("turn.ended", 1).await;
    assert!(l.agent.resume(l.thread).await.is_err());
}

// NFR-loop-4
#[tokio::test]
async fn two_bots_do_not_hold_each_other_up() {
    let slow = Probe::slow("slow", Duration::from_secs(30));
    let rule = |r: &Request| {
        if all_text(r, Role::User).contains("甲") && results_in(r) == 0 {
            Reply::calls(&[("s", "slow", json!({}))])
        } else {
            Reply::text("乙好了")
        }
    };
    let l = lp("two-bots", vec![slow], None, rule).await;
    let second =
        l.db.create_bot(anybot_store::NewBot {
            name: "乙".into(),
            description: String::new(),
            instructions: String::new(),
            face: anybot_core::face_from_name("乙"),
            pinned: true,
            sort: None,
            group_id: None,
        })
        .await
        .unwrap()
        .id;
    l.db.set_bot_models(second, l.db.get_bot_models(l.bot).await.unwrap())
        .await
        .unwrap();
    let t2 = l.db.thread_for_bot(second).await.unwrap().unwrap().id;
    l.say("c1", "甲來做").await;
    l.wait("tool.started", 1).await;
    let began = Instant::now();
    l.agent
        .send(t2, "c2".into(), "乙來答".into(), crate::SendMode::Queue)
        .await
        .unwrap();
    crate::test_support::wait_for(&l.db, t2, "turn.ended", 1).await;
    assert!(
        began.elapsed() < Duration::from_secs(2),
        "the second Bot waited for the first"
    );
    assert!(
        l.agent.is_running(l.thread),
        "the first is still in its tool"
    );
    l.agent.stop(l.thread);
    l.wait("turn.ended", 1).await;
}

/// A model that keeps nothing of what it is asked, so only the loop is measured.
struct Quick(std::sync::atomic::AtomicUsize);

impl crate::Gateway for Quick {
    fn chat(
        &self,
        _provider_id: i64,
        req: Request,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<
                    Output = Result<
                        tokio::sync::mpsc::Receiver<anybot_provider::Event>,
                        anybot_provider::ProviderError,
                    >,
                > + Send
                + '_,
        >,
    > {
        let k = self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let reply = if req.max_tokens.is_some() {
            Reply::text("標題")
        } else if k >= STEPS {
            Reply::text("做完了")
        } else {
            Reply::calls(&[("c", "look", json!({ "n": k }))])
        };
        Box::pin(async move {
            let (tx, rx) = tokio::sync::mpsc::channel(16);
            tokio::spawn(async move {
                for e in reply.events {
                    let _ = tx.send(e).await;
                }
            });
            Ok(rx)
        })
    }
}

const STEPS: usize = 1000;

// NFR-loop-1
/// 1,000 steps with a model and a tool that cost nothing: what is left is
/// the loop. Run in release: `cargo test --release -p anybot-agent -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "slow in a debug build; run with --release"]
async fn the_loop_costs_at_most_ten_milliseconds_a_step() {
    let probe = Probe::new("look", |_| ToolOutput::ok("好"));
    let mut tb =
        anybot_tools::Toolbox::empty().with_gate(Arc::new(anybot_tools::test_support::AllowAll));
    tb.register(probe.clone());
    let gw = Arc::new(Quick(std::sync::atomic::AtomicUsize::new(0)));
    let (db, agent, _bot, thread) = crate::test_support::build("perf-loop", 1, gw, tb).await;
    let began = Instant::now();
    agent
        .send(thread, "c1".into(), "做".into(), crate::SendMode::Queue)
        .await
        .unwrap();
    for _ in 0..6000 {
        let done = db
            .thread_events_of_kind(thread, "turn.ended", 0, u64::MAX)
            .await
            .unwrap();
        if !done.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let each = began.elapsed() / u32::try_from(STEPS).unwrap();
    eprintln!("1,000 steps: {each:?} a step");
    assert_eq!(probe.count(), STEPS);
    assert!(each <= Duration::from_millis(10), "{each:?} a step");
}

#[tokio::test]
async fn after_a_crash_the_model_is_told_with_the_commands_that_died() {
    let rule = |r: &Request| {
        if all_text(r, Role::User).contains("上一輪被中斷") {
            Reply::text("我先確認狀況")
        } else {
            Reply::text("好")
        }
    };
    let l = lp("crash-note", Vec::new(), None, rule).await;
    let ev = |kind: &str, turn: Option<i64>, body: serde_json::Value| {
        let mut e = crate::test_support::ev(l.thread, turn, kind, &body);
        e.bot_id = Some(l.bot);
        e
    };
    // the server ran a turn and a background command when it was killed
    l.db.append(ev("chat.user", None, json!({ "text": "跑 make" })))
        .await
        .unwrap();
    l.db.append(ev("turn.started", Some(1), json!({})))
        .await
        .unwrap();
    let step = json!({ "step": 1, "text": "先跑", "calls": [] });
    l.db.append(ev("step.model", Some(1), step)).await.unwrap();
    let job = json!({ "id": 3, "command": "make all" });
    l.db.append(ev("job.started", None, job)).await.unwrap();
    tokio::time::sleep(Duration::from_millis(5)).await;
    // AnyBot starts again
    let tools =
        anybot_tools::Toolbox::empty().with_gate(Arc::new(anybot_tools::test_support::AllowAll));
    let agent = crate::Agent::with_toolbox(l.db.clone(), l.gw.clone(), tools);
    agent.resume(l.thread).await.unwrap();
    crate::test_support::wait_for(&l.db, l.thread, "turn.ended", 2).await;
    let told = all_text(&l.gw.steps()[0], Role::User);
    assert!(told.contains("上一輪被中斷"), "{told}");
    assert!(told.contains("#3 make all"), "{told}");
    // told once: the command is closed in the log
    let ended = l.bodies("job.ended").await;
    assert_eq!(ended.len(), 1);
    assert_eq!(ended[0]["by"], "restart");
    assert_eq!(l.bodies("loop.hint").await.len(), 1);
}
