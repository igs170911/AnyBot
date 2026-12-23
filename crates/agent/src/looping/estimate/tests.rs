//! Tests of the length estimate and what it learns from the log.

use anybot_provider::{Message, Role};
use proptest::prelude::*;
use serde_json::json;

use super::*;
use crate::test_support::ev;

/// What a service might count for a text: Chinese 1.4 tokens a character,
/// English 0.3 a character (a recorded conversation is not available offline,
/// so this stands for the service's own count).
fn service_count(messages: &[Message]) -> u64 {
    let t: f64 = messages
        .iter()
        .map(|m| {
            let s = m.text_joined();
            let other = s.chars().filter(|c| !c.is_ascii()).count() as f64;
            let ascii = s.chars().count() as f64 - other;
            other * 1.4 + ascii * 0.3 + 4.0
        })
        .sum();
    t.round() as u64
}

fn talk(zh: usize, en: usize) -> Vec<Message> {
    vec![
        Message::text(Role::User, "你好嗎".repeat(zh)),
        Message::text(Role::Assistant, "fine thanks ".repeat(en)),
    ]
}

#[test]
fn the_estimate_is_within_fifteen_percent_once_it_has_learned_from_one_call() {
    let mut est = Estimator::default();
    let first = talk(40, 30);
    est.learn(Estimator::raw(&first, &[]), service_count(&first));
    for (zh, en) in [(10, 5), (200, 100), (600, 40), (30, 900)] {
        let m = talk(zh, en);
        let (got, real) = (est.estimate(&m, &[]) as f64, service_count(&m) as f64);
        assert!(
            (got - real).abs() / real <= 0.15,
            "{zh}/{en}: guessed {got}, counted {real}"
        );
    }
}

fn call(model: &str, input: u64, est: u64) -> Event {
    logged(&json!({ "provider_id": 1, "model": model, "input": input, "est_input": est }))
}

fn logged(body: &Value) -> Event {
    Event {
        seq: 1,
        at_ms: 0,
        data: ev(1, Some(1), "model.call", body),
    }
}

fn model(name: &str) -> BotModel {
    BotModel {
        rank: 0,
        provider_id: 1,
        model: name.into(),
        thinking: "auto".into(),
    }
}

fn recalled(events: &[Event], name: &str) -> Estimator {
    let mut est = Estimator::default();
    est.recall(events, Some(&model(name)));
    est
}

#[test]
fn the_models_own_latest_call_counts_before_a_newer_one_of_another() {
    let log = [
        call("a", 1_000, 1_000),
        call("a", 2_000, 1_000),
        call("b", 900, 1_000),
    ];
    assert!((recalled(&log, "a").factor - 2.0).abs() < 1e-9);
    assert!((recalled(&log, "new").factor - 0.9).abs() < 1e-9);
    // what another model read says nothing about what this one can
    assert!(recalled(&log, "a").was_read(2_500));
    assert!(!recalled(&log, "a").was_read(2_501));
    assert!(!recalled(&log, "new").was_read(1));
}

#[test]
fn a_count_that_leaves_the_cached_part_out_does_not_make_the_conversation_short() {
    let est = recalled(&[call("a", 1_500, 1_000), call("a", 12, 50_000)], "a");
    assert!((est.factor - 1.5).abs() < 1e-9);
}

proptest! {
    // INV-ctx-6
    #[test]
    fn the_factor_does_not_care_which_part_of_the_prompt_came_from_a_cache(
        fresh in 0u64..200_000, read in 0u64..200_000, write in 0u64..200_000, est in 1u64..200_000,
    ) {
        let total = fresh + read + write;
        prop_assume!(total > 0);
        let split = recalled(&[logged(&json!({
            "input": fresh, "cache_read": read, "cache_write": write, "est_input": est,
        }))], "a");
        let whole = recalled(&[logged(&json!({ "input": total, "est_input": est }))], "a");
        prop_assert!((split.factor - whole.factor).abs() < 1e-9);
    }

    // INV-ctx-10: the turn learns call by call, the bar from the log afterwards
    #[test]
    fn what_a_turn_learned_and_what_the_log_says_are_the_same(
        calls in prop::collection::vec((1u64..300_000, 1u64..300_000), 1..8),
    ) {
        let (mut turn, mut log) = (Estimator::default(), Vec::new());
        for (raw, actual) in calls {
            turn.learn(raw, actual);
            log.push(call("a", actual, raw));
        }
        let bar = recalled(&log, "a");
        prop_assert!((turn.factor - bar.factor).abs() < 1e-9, "{turn:?} against {bar:?}");
        prop_assert_eq!(turn.most, bar.most);
    }
}
