//! Tests of messages sent while a turn works (#292): how the model reads
//! them, and the turn not ending while one waits.

use std::sync::Arc;
use std::time::Duration;

use proptest::prelude::*;
use serde_json::json;
use tokio::sync::Notify;

use crate::SendMode;
use crate::test_support::ev;
use crate::test_support::lp::lp;
use crate::test_support::scripted::{Probe, Reply, all_text, results_in};
use anybot_provider::{Part, Request, Role};
use anybot_store::Event;

// FR-loop-6
#[tokio::test]
async fn an_interjection_during_the_last_answer_keeps_the_turn_going() {
    let go = Arc::new(Notify::new());
    let held = go.clone();
    let rule = move |r: &Request| {
        let user = all_text(r, Role::User);
        if user.contains("再來") {
            Reply::text("又好了")
        } else if user.contains("改成藍色") {
            Reply::text("好，改成藍色")
        } else if results_in(r) == 0 {
            Reply::calls(&[("x1", "look", json!({}))])
        } else {
            // the answer that would end the turn waits for the message below
            Reply::text("做好了紅色").held(&held)
        }
    };
    let l = lp("interject-end", vec![Probe::ok("look")], None, rule).await;
    l.say("c1", "做").await;
    for _ in 0..1000 {
        if l.gw.steps().len() == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(l.gw.steps().len(), 2, "the last answer is on its way");
    l.agent
        .send(l.thread, "c2".into(), "改成藍色".into(), SendMode::Now)
        .await
        .unwrap();
    go.notify_one();
    l.wait("turn.ended", 1).await;
    l.idle().await;
    assert_eq!(l.ended().await["reason"], "done");
    let steps = l.gw.steps();
    assert_eq!(steps.len(), 3);
    let asked = all_text(&steps[2], Role::User);
    assert!(asked.contains("使用者在你做事時傳了訊息") && asked.contains("先回答他"));
    // what the model said before it read the message stays before it
    assert!(all_text(&steps[2], Role::Assistant).contains("做好了紅色"));
    let done = l.bodies("text.done").await;
    assert_eq!(done[0]["final"], "好，改成藍色");
    // the message did not also become a turn of its own: the next one is the next question's
    l.say("c3", "再來").await;
    l.wait("turn.ended", 2).await;
    let done = l.bodies("text.done").await;
    assert_eq!((done.len(), &done[1]["text"]), (2, &json!("又好了")));
}

#[test]
fn an_interjection_is_wrapped_when_the_conversation_is_built_again() {
    let at = |seq: u64, kind: &str, body: serde_json::Value| Event {
        seq,
        at_ms: 0,
        data: ev(1, None, kind, &body),
    };
    let events = vec![
        at(1, "chat.user", json!({ "text": "做" })),
        at(
            2,
            "chat.user",
            json!({ "text": "等等", "interjected": true }),
        ),
    ];
    let m = crate::build_messages("", &events);
    let Part::Text(first) = &m[1].content[0] else {
        unreachable!()
    };
    let Part::Text(second) = &m[1].content[1] else {
        unreachable!()
    };
    assert_eq!(first, "做");
    assert_eq!(second, &crate::words::interjected("等等"));
}

/// How many times the words are in what the model reads.
fn times(r: &Request, words: &str) -> usize {
    all_text(r, Role::User).matches(words).count()
}

// INV-turn-6: a queued message the person has go in now, while tools run, is read at the next step of that turn.
#[tokio::test]
async fn a_queued_message_sent_in_now_is_read_at_the_next_step_and_once() {
    let rule = |r: &Request| match results_in(r) {
        n @ 0..3 => Reply::calls(&[("x", "slow", json!({ "n": n }))]),
        _ => Reply::text("好"),
    };
    let slow = Probe::slow("slow", Duration::from_millis(300));
    let l = lp("interject-promote", vec![slow], None, rule).await;
    l.say("c1", "做").await;
    l.wait("tool.started", 1).await;
    let queue = |id: &str, text: &str| {
        l.agent
            .send(l.thread, id.into(), text.into(), SendMode::Queue)
    };
    queue("c2", "慢慢來").await.unwrap();
    let q = queue("c3", "改成藍色").await.unwrap();
    assert!(l.agent.promote_queued(l.thread, q.seq).await.unwrap());
    let page = l.agent.messages(l.thread, None, 50).await.unwrap();
    let waiting: Vec<_> = page
        .queue
        .iter()
        .map(|q| (q.text.as_str(), q.now))
        .collect();
    assert_eq!(waiting, [("慢慢來", false), ("改成藍色", true)]);
    l.wait("turn.ended", 2).await;
    l.idle().await;
    let steps = l.gw.steps();
    assert_eq!(times(&steps[1], "改成藍色"), 1, "read at the next step");
    assert_eq!(times(&steps[1], "慢慢來"), 0, "the other one still waits");
    let next_turn = steps.last().unwrap();
    assert_eq!(times(next_turn, "慢慢來"), 1);
    assert_eq!(times(next_turn, "改成藍色"), 1, "and not said again");
    let said = l.bodies("chat.user").await;
    let texts: Vec<_> = said.iter().filter_map(|b| b["text"].as_str()).collect();
    assert_eq!(texts, ["做", "改成藍色", "慢慢來"]);
}

// A turn that waits at a card reads nothing else: the message sent in now is the answer, as one just written is.
#[tokio::test]
async fn a_queued_message_sent_in_now_answers_the_card_the_turn_waits_at() {
    let rule = |r: &Request| match results_in(r) {
        n @ 0..2 => Reply::calls(&[("x", "slow", json!({ "n": n }))]),
        _ => Reply::text("好"),
    };
    let slow = Probe::slow("slow", Duration::from_millis(100));
    let l = lp("interject-card", vec![slow], None, rule).await;
    l.set("bot.max_steps", json!(1)).await;
    l.say("c1", "做").await;
    l.wait("tool.started", 1).await;
    let q = l
        .agent
        .send(l.thread, "c2".into(), "改成藍色".into(), SendMode::Queue)
        .await
        .unwrap();
    l.wait("loop.paused", 1).await;
    assert!(l.agent.promote_queued(l.thread, q.seq).await.unwrap());
    l.wait("loop.resolved", 1).await;
    l.agent.stop(l.thread);
    l.wait("turn.ended", 1).await;
    assert_eq!(l.bodies("chat.user").await.len(), 2);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]
    // INV-turn-3, INV-turn-6: whenever they are sent, sent in now, or sent in twice, each is in the conversation once.
    #[test]
    fn messages_sent_in_now_at_any_moment_are_read_once(
        plan in prop::collection::vec((0u64..25, prop::option::of(0u64..25), any::<bool>()), 1..5),
    ) {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        rt.block_on(async {
            let rule = |r: &Request| match results_in(r) {
                n @ 0..5 => Reply::calls(&[("x", "slow", json!({ "n": n }))]),
                _ => Reply::text("好"),
            };
            let slow = Probe::slow("slow", Duration::from_millis(10));
            let l = lp("inv-promote", vec![slow], None, rule).await;
            l.say("c", "做").await;
            let mut want = vec!["做".to_owned()];
            for (n, (wait, promote, twice)) in plan.into_iter().enumerate() {
                tokio::time::sleep(Duration::from_millis(wait)).await;
                let text = format!("m{n}");
                let q = l.agent.send(l.thread, format!("c{n}"), text.clone(), SendMode::Queue).await.unwrap();
                want.push(text);
                if let Some(wait) = promote.filter(|_| q.queued) {
                    tokio::time::sleep(Duration::from_millis(wait)).await;
                    let again = l.agent.promote_queued(l.thread, q.seq).await.unwrap();
                    if again && twice {
                        l.agent.promote_queued(l.thread, q.seq).await.unwrap();
                    }
                }
            }
            l.idle().await;
            let mut said: Vec<String> = l.bodies("chat.user").await.iter()
                .map(|b| b["text"].as_str().unwrap().to_owned()).collect();
            said.sort();
            want.sort();
            prop_assert_eq!(said, want);
            prop_assert!(l.agent.messages(l.thread, None, 50).await.unwrap().queue.is_empty());
            Ok(())
        })?;
    }
}
