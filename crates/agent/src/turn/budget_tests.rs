//! A turn is not ended by a count of calls, a clock or a token total nobody can see:
//! the only limit that stops it to ask is the step limit (INV-turn-4). What the Bot is
//! set to is read once, when the turn starts (FR-bot-22).

use std::sync::Arc;
use std::time::Duration;

use anybot_provider::{Event, Request};
use anybot_store::{NewBot, Target};
use anybot_tools::{Tool, Toolbox};
use serde_json::json;

use crate::test_support::lp::lp;
use crate::test_support::scripted::{Probe, Reply, results_in};
use crate::test_support::{Fake, Step, build, wait_for};

/// Asks for the tool `n` times, then answers.
fn working(n: usize) -> impl Fn(&Request) -> Reply + Send + Sync + 'static {
    move |r| {
        if results_in(r) < n {
            Reply::calls(&[("c", "look", json!({ "n": results_in(r) }))])
        } else {
            Reply::text("都做完了")
        }
    }
}

// INV-turn-4
#[tokio::test]
async fn a_task_of_forty_five_steps_is_done_not_cut_at_forty() {
    let l = lp("budget-steps", vec![Probe::ok("look")], None, working(45)).await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done");
    assert_eq!(l.gw.steps().len(), 46);
}

// INV-turn-4
#[tokio::test(start_paused = true)]
async fn a_tool_that_takes_eleven_minutes_does_not_end_the_turn_afterwards() {
    let slow = Probe::slow("look", Duration::from_secs(11 * 60));
    let l = lp("budget-time", vec![slow], None, working(1)).await;
    l.say("c1", "做").await;
    // the clock is paused: it jumps ahead while everything waits for the tool
    for _ in 0..3600 {
        if l.kinds().await.iter().any(|k| k == "turn.ended") {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    assert_eq!(l.ended().await["reason"], "done");
    assert_eq!(l.gw.steps().len(), 2);
}

// INV-turn-4
#[tokio::test]
async fn a_turn_that_reads_more_than_two_million_tokens_is_still_done() {
    let rule = |r: &Request| {
        let mut reply = working(4)(r);
        // each call reports a million tokens read
        reply.events.insert(
            0,
            Event::Usage {
                input: 1_000_000,
                output: 10,
                cache_read: 0,
                cache_write: 0,
            },
        );
        reply
    };
    let l = lp("budget-tokens", vec![Probe::ok("look")], None, rule).await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done");
    assert_eq!(l.gw.steps().len(), 5);
}

/// What one request was told: the model, the instructions, whether the tool was on offer.
fn told(r: &Request) -> (String, bool, bool) {
    let system = r.messages[0].text_joined();
    let tool = r.tools.iter().any(|t| t.name == "t");
    (r.model.clone(), system.contains("你是測試"), tool)
}

// FR-bot-22
#[tokio::test]
async fn changing_the_bot_leaves_the_running_turn_alone_and_counts_from_the_next() {
    let fake = Arc::new(Fake::default());
    let tools = Toolbox::empty()
        .with_gate(Arc::new(anybot_tools::test_support::AllowAll))
        .with_tools([Probe::in_category("t", "browser") as Arc<dyn Tool>]);
    let (db, agent, bot, thread) = build("budget-steady", 1, fake.clone(), tools).await;
    let gate = Arc::new(tokio::sync::Notify::new());
    // the first step waits in the middle until the Bot has been changed
    fake.script_then(
        1,
        vec![vec![
            Step::Text("先看一下"),
            Step::Gate(gate.clone()),
            Step::Call("{}".into()),
            Step::Done,
        ]],
    );
    let say = |id: &str| {
        let (agent, id) = (agent.clone(), id.to_owned());
        async move {
            let mode = crate::SendMode::Queue;
            agent.send(thread, id, "做".into(), mode).await.unwrap();
        }
    };
    say("c1").await;
    wait_for(&db, thread, "turn.started", 1).await;
    let old = db.get_bot(bot).await.unwrap().unwrap();
    let new = NewBot {
        name: old.name,
        description: old.description,
        instructions: "你是改過的".into(),
        face: old.face,
        pinned: old.pinned,
        sort: None,
        group_id: None,
    };
    db.update_bot(bot, new).await.unwrap();
    let mut models = db.get_bot_models(bot).await.unwrap();
    models[0].model = "changed".into();
    db.set_bot_models(bot, models).await.unwrap();
    let target = Target::Bot(bot);
    db.set_setting("bot.tools.browser", target, json!(false), "test")
        .await
        .unwrap();
    gate.notify_one();
    wait_for(&db, thread, "turn.ended", 1).await;
    say("c2").await;
    wait_for(&db, thread, "turn.ended", 2).await;
    let seen: Vec<_> = fake.calls().iter().map(|(_, r)| told(r)).collect();
    assert_eq!(
        seen,
        [
            ("m0".to_owned(), true, true),
            ("m0".to_owned(), true, true),
            ("changed".to_owned(), false, false)
        ],
        "both steps of the running turn read the Bot as it was"
    );
}
