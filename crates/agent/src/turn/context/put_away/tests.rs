//! Tests of a conversation whose summary cannot be written.

use anybot_provider::{ErrorKind, Event as Said, Request, Role};
use proptest::prelude::*;

use super::*;
use crate::looping::Estimator;
use crate::test_support::ev;
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Reply, all_text, is_aside};

const WINDOW: u64 = 30_000;

fn at(seq: u64, kind: &str, body: &Value) -> Event {
    Event {
        seq,
        at_ms: 0,
        data: ev(1, Some(1), kind, body),
    }
}

/// A name, and what the model answers when a summary is asked for.
type Case = (&'static str, fn() -> Reply);

/// `n` turns of one step with a service that counts three tokens for each guessed, and `aside` for a summary.
/// How full the bar said it was after each.
async fn chat(name: &str, n: usize, aside: fn() -> Reply) -> (L, Vec<u32>) {
    let rule = move |r: &Request| {
        if is_aside(r) {
            return aside();
        }
        let mut reply = Reply::text(&"答".repeat(500));
        for e in &mut reply.events {
            if let Said::Usage { input, .. } = e {
                *input = Estimator::raw(&r.messages, &r.tools) * 3;
            }
        }
        reply
    };
    let l = lp(name, vec![], None, rule).await;
    l.tune(|t| t.window = WINDOW);
    let mut bar = Vec::new();
    for i in 0..n {
        l.say(&format!("c{i}"), &format!("第{i}句{}", "問".repeat(500)))
            .await;
        l.wait("turn.ended", i + 1).await;
        l.idle().await;
        bar.push(l.agent.context_info(l.thread).await.unwrap().percent);
    }
    (l, bar)
}

// INV-ctx-13
#[tokio::test]
async fn a_conversation_whose_summary_always_fails_stops_growing() {
    let cases: [Case; 3] = [
        ("away-short", || Reply::text(&"摘".repeat(20))),
        ("away-empty", || Reply::text("")),
        ("away-error", || Reply::fail(ErrorKind::Other)),
    ];
    for (name, aside) in cases {
        let (l, bar) = chat(name, 24, aside).await;
        assert!(bar.iter().all(|p| *p < 100), "{name}: {bar:?}");
        let ends = l.bodies("turn.ended").await;
        assert!(ends.iter().all(|e| e["reason"] == "done"), "{ends:?}");
        let steps = l.gw.steps();
        let said = |r: &Request| {
            let read = all_text(r, Role::User);
            read.matches(crate::summary_words::PUT_AWAY).count()
        };
        assert_eq!(steps.iter().map(said).max(), Some(1), "{name}");
        let newest = format!("第23句{}", "問".repeat(500));
        assert!(all_text(steps.last().unwrap(), Role::User).contains(&newest));
        assert!(l.bodies("turn.note").await.iter().any(|b| {
            b["text"]
                .as_str()
                .is_some_and(|t| t.contains("note_put_away"))
        }));
    }
}

#[test]
fn only_failures_the_model_answered_after_count() {
    let note = json!({ "text": anybot_core::coded(FAILED, &[]) });
    let call = |error: Value, purpose: Value| json!({ "error_kind": error, "purpose": purpose });
    let answered = call(Value::Null, Value::Null);
    let mut log = Vec::new();
    // the service is away: the turn fails too
    for _ in 0..5 {
        log.push(at(1, "turn.note", &note));
        log.push(at(1, "model.call", &call(json!("temporary"), Value::Null)));
        log.push(at(1, "model.call", &call(Value::Null, json!("title"))));
    }
    assert_eq!(failures(&log), 0);
    log.push(at(1, "model.call", &answered));
    log.push(at(1, "model.call", &answered));
    assert_eq!(failures(&log), 1);
    log.push(at(1, "turn.note", &note));
    log.push(at(1, "model.call", &answered));
    assert_eq!(failures(&log), 2);
    // a summary since: they are over
    log.push(at(2, "context.summary", &json!({ "text": "好" })));
    assert_eq!(failures(&log), 0);
}

#[test]
fn the_summary_before_is_kept_and_the_line_is_said_once() {
    let first = text_of(Some("目標：蓋島"), Some("短的"));
    let log = [at(1, "context.summary", &json!({ "text": first }))];
    let kept = earlier(&log).unwrap();
    assert_eq!(kept, "目標：蓋島\n\n短的");
    let again = text_of(Some(&kept), None);
    assert_eq!(again.matches(crate::summary_words::PUT_AWAY).count(), 1);
    assert!(again.contains("目標：蓋島"));
    let only = [at(
        1,
        "context.summary",
        &json!({ "text": text_of(None, None) }),
    )];
    assert_eq!(earlier(&only), None);
}

proptest! {
    #[test]
    fn what_is_clipped_is_the_start_and_never_longer(text in "\\PC{0,40}", n in 0usize..30) {
        let got = clip(&text, n);
        prop_assert!(got.chars().count() <= n + 1);
        prop_assert!(text.starts_with(got.trim_end_matches('…')) || got == text);
    }
}
