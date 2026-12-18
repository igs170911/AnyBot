//! `batch` written live: each step is done as soon as the model has written it (`ctx.more`).

use anybot_screen::Act;
use proptest::prelude::*;
use serde_json::{Value, json};

use crate::support::open_world;

fn head() -> Value {
    json!({"action": "batch"})
}

fn click(name: &str) -> Value {
    json!({"action": "click", "name": name})
}

// only a batch can be taken step by step; the permit check and the other wrappers keep that
#[tokio::test]
async fn only_a_batch_takes_its_steps_one_by_one() {
    let w = open_world("screen-batch-live-field").await;
    assert_eq!(w.tool().items_field(&head()), Some("steps"));
    assert_eq!(w.tool().items_field(&click("1")), None);
    assert_eq!(w.tool().items_field(&json!({})), None);
}

// the first step is done while the second is not written yet
#[tokio::test]
async fn a_live_batch_does_a_step_before_the_next_one_is_written() {
    let w = open_world("screen-batch-live").await;
    w.shot().await;
    let seen_first = std::sync::atomic::AtomicUsize::new(usize::MAX);
    let out = w
        .call_live(head(), |tx, _stop| async {
            tx.send(click("1"));
            w.wait_acts(1).await;
            seen_first.store(w.fake.acts().len(), std::sync::atomic::Ordering::SeqCst);
            tx.send(click("2"));
            drop(tx);
        })
        .await;
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(seen_first.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(w.fake.acts().len(), 2);
    assert!(out.text.contains("第 1 步") && out.text.contains("第 2 步"));
}

// a step that may not be in a batch stops it there: what came before is done, what comes after is not
#[tokio::test]
async fn a_live_batch_stops_at_the_step_that_may_not_be_done() {
    let w = open_world("screen-batch-live-ban").await;
    w.shot().await;
    let out = w
        .call_live(head(), |tx, _stop| async move {
            tx.send(click("1"));
            tx.send(json!({"action": "open_app", "app": "files"}));
            tx.send(click("2"));
        })
        .await;
    assert!(out.is_error, "{}", out.text);
    assert!(out.text.contains("第 2 步沒做成"), "{}", out.text);
    assert_eq!(w.fake.acts().len(), 1);
}

#[tokio::test]
async fn a_live_batch_stops_after_sixteen_steps() {
    let w = open_world("screen-batch-live-many").await;
    w.shot().await;
    let out = w
        .call_live(head(), |tx, _stop| async move {
            for i in 0..17 {
                tx.send(click(if i % 2 == 0 { "1" } else { "2" }));
            }
        })
        .await;
    assert!(
        out.is_error && out.text.contains("第 17 步沒做成"),
        "{}",
        out.text
    );
    assert_eq!(w.fake.acts().len(), 16);
}

#[tokio::test]
async fn a_live_batch_with_one_step_says_it_wants_two() {
    let w = open_world("screen-batch-live-one").await;
    w.shot().await;
    let out = w
        .call_live(head(), |tx, _stop| async move {
            tx.send(click("1"));
        })
        .await;
    assert!(out.is_error && out.text.contains("2 到 16"), "{}", out.text);
    assert_eq!(w.fake.acts().len(), 1);
}

#[tokio::test]
async fn a_live_batch_does_not_go_on_after_stop() {
    let w = open_world("screen-batch-live-stop").await;
    w.shot().await;
    let w = &w;
    let out = w
        .call_live(head(), |tx, stop| async move {
            tx.send(click("1"));
            w.wait_acts(1).await;
            let _ = stop.send(true);
            tx.send(click("2"));
        })
        .await;
    assert!(
        out.is_error && out.text.contains("按了停止"),
        "{}",
        out.text
    );
    assert_eq!(w.fake.acts().len(), 1);
}

#[tokio::test]
async fn a_number_before_any_look_is_not_acted_on_in_a_live_batch() {
    let w = open_world("screen-batch-live-guess").await;
    let out = w
        .call_live(head(), |tx, _stop| async move {
            tx.send(json!({"action": "click", "id": 3}));
            tx.send(click("2"));
        })
        .await;
    assert!(
        out.is_error && out.text.contains("編號是猜的"),
        "{}",
        out.text
    );
    assert!(w.fake.acts().is_empty());
}

fn names() -> impl Strategy<Value = Vec<&'static str>> {
    prop::collection::vec(prop::sample::select(vec!["1", "2", "Display"]), 2..8)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    // INV-early-5
    #[test]
    fn a_live_batch_answers_in_the_words_of_the_same_batch_written_whole(list in names()) {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let steps: Vec<Value> = list.iter().map(|n| click(n)).collect();
            let whole = open_world("screen-batch-same-a").await;
            whole.shot().await;
            let a = whole.call(json!({"action": "batch", "steps": steps})).await;
            let live = open_world("screen-batch-same-b").await;
            live.shot().await;
            let b = live
                .call_live(head(), |tx, _stop| {
                    let steps = steps.clone();
                    async move {
                        for s in steps {
                            tx.send(s);
                        }
                    }
                })
                .await;
            assert_eq!(a.text, b.text);
            assert_eq!(a.is_error, b.is_error);
            assert_eq!(whole.fake.acts().len(), live.fake.acts().len());
            assert!(matches!(live.fake.acts()[0], Act::Click { .. }));
        });
    }
}
