//! Tests of the resting list, with a clock the test moves by hand.

use std::time::{Duration, Instant};

use anybot_store::BotModel;

use super::Cooldown;

const SPAN: Duration = Duration::from_secs(60);

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

#[test]
fn an_unknown_model_is_not_resting() {
    let c = Cooldown::new(SPAN);
    assert!(!c.is_cooling_at(1, "m", Instant::now()));
}

// FR-prov-21
#[test]
fn a_model_rests_until_the_span_is_over() {
    let c = Cooldown::new(SPAN);
    let t0 = Instant::now();
    c.put_at(1, "m", t0);
    assert!(c.is_cooling_at(1, "m", t0));
    assert!(c.is_cooling_at(1, "m", t0 + secs(59)));
    // the last moment of the span is already free
    assert!(!c.is_cooling_at(1, "m", t0 + SPAN));
}

#[test]
fn it_is_back_for_good_after_the_span() {
    let c = Cooldown::new(SPAN);
    let t0 = Instant::now();
    c.put_at(1, "m", t0);
    assert!(!c.is_cooling_at(1, "m", t0 + secs(61)));
    // the entry was dropped, so even an earlier clock does not bring it back
    assert!(!c.is_cooling_at(1, "m", t0));
    assert!(c.until.lock().unwrap().is_empty());
}

#[test]
fn putting_again_starts_the_span_over() {
    let c = Cooldown::new(SPAN);
    let t0 = Instant::now();
    c.put_at(1, "m", t0);
    c.put_at(1, "m", t0 + secs(50));
    assert!(c.is_cooling_at(1, "m", t0 + secs(100)));
    assert!(!c.is_cooling_at(1, "m", t0 + secs(110)));
}

#[test]
fn services_and_models_rest_on_their_own() {
    let c = Cooldown::new(SPAN);
    let t0 = Instant::now();
    c.put_at(1, "a", t0);
    assert!(c.is_cooling_at(1, "a", t0));
    assert!(!c.is_cooling_at(1, "b", t0), "same service, other model");
    assert!(!c.is_cooling_at(2, "a", t0), "other service, same model");
    c.put_at(2, "a", t0 + secs(30));
    assert!(!c.is_cooling_at(1, "a", t0 + secs(61)));
    assert!(c.is_cooling_at(2, "a", t0 + secs(61)));
}

#[test]
fn a_zero_span_never_rests() {
    let c = Cooldown::new(Duration::ZERO);
    let t0 = Instant::now();
    c.put_at(1, "m", t0);
    assert!(!c.is_cooling_at(1, "m", t0));
}

#[test]
fn the_public_calls_use_the_real_clock() {
    let c = Cooldown::new(Duration::from_secs(3600));
    c.put(1, "m");
    assert!(c.is_cooling(1, "m"));
    assert!(!c.is_cooling(1, "other"));
}

fn m(provider_id: i64, model: &str) -> BotModel {
    BotModel {
        rank: 0,
        provider_id,
        model: model.into(),
        thinking: "auto".into(),
    }
}

#[tokio::test]
async fn resting_models_are_left_out_unless_all_rest() {
    let s = crate::test_support::setup("turn-candidates", 2).await;
    s.agent.inner.cooldown.put(1, "a");
    let got = s.agent.ready_models(vec![m(1, "a"), m(2, "b")]);
    assert_eq!(got, vec![m(2, "b")]);
    s.agent.inner.cooldown.put(2, "b");
    let got = s.agent.ready_models(vec![m(1, "a"), m(2, "b")]);
    assert_eq!(got.len(), 2);
}
