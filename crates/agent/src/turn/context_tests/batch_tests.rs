//! Tests of collapsing old tool results in batches: between batches the
//! history is left alone, so the provider's prompt cache stays valid.

use anybot_provider::{Part, Request, Role};
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Probe, Reply, all_text, is_aside, is_summary};
use anybot_tools::ToolOutput;

const WINDOW: u64 = 12_000;
const MARK: &str = "較早的對話已整理成摘要";

/// What a run of a looping model looked like from outside.
struct Run {
    steps: Vec<Request>,
    collapsed: usize,
    /// How many steps the first summary asked for covers (it is written
    /// from what was said before the step it starts at, so this does not
    /// depend on how fast the background task runs).
    summary_at: Option<usize>,
}

/// Tool results of the given lengths, one per step, then the answer.
async fn run(lens: Vec<usize>, window: u64, batch: Option<u32>, said: usize) -> Run {
    let n = lens.len();
    let calls = Arc::new(AtomicUsize::new(0));
    let tool = {
        let (calls, lens) = (calls.clone(), lens);
        Probe::new("look", move |_| {
            let k = calls.fetch_add(1, Ordering::SeqCst);
            let len = lens.get(k).copied().unwrap_or(0);
            ToolOutput::ok(format!("{k:06}{}", "x".repeat(len)))
        })
    };
    let written = AtomicUsize::new(0);
    // the steps asked so far: old results are collapsed or summarised away, so they cannot be counted in the request
    let asked = AtomicUsize::new(0);
    let rule = move |r: &Request| {
        if is_aside(r) {
            let n = written.fetch_add(1, Ordering::SeqCst);
            return Reply::summary(&format!("目標：測試{n}"));
        }
        let k = asked.fetch_add(1, Ordering::SeqCst);
        if k >= n {
            Reply::text("好")
        } else {
            let said = format!("【步驟{}】{}", k + 1, "字".repeat(said));
            Reply::calls(&[("c", "look", json!({ "n": k }))]).with_text(&said)
        }
    };
    let l: L = lp("ctx-batch", vec![tool], None, rule).await;
    l.tune(|t| {
        t.window = window;
        t.keep = 2;
        if let Some(b) = batch {
            t.collapse_batch_pct = b;
        }
    });
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    let all = l.gw.requests();
    let summary_at = all
        .iter()
        .find(|r| is_summary(r))
        .map(|r| all_text(r, Role::User).matches("【步驟").count());
    Run {
        steps: l.gw.steps(),
        collapsed: l.bodies("context.collapsed").await.len(),
        summary_at,
    }
}

fn collapsed_notes(r: &Request) -> usize {
    r.messages
        .iter()
        .flat_map(|m| &m.content)
        .filter(|p| matches!(p, Part::ToolResult { content, .. } if content.contains("結果已收起")))
        .count()
}

/// The text of the summary message the model reads, if there is one.
fn summary_in(r: &Request) -> Option<String> {
    r.messages
        .iter()
        .map(anybot_provider::Message::text_joined)
        .find(|t| t.contains(MARK))
}

/// Steps after which the next request is not an extension of this one.
fn rewrites(steps: &[Request]) -> usize {
    steps
        .windows(2)
        .filter(|w| !w[1].messages.starts_with(&w[0].messages))
        .count()
}

/// Steps where the history was rewritten for a reason other than a new
/// collapse or a summary taking effect.
fn unexplained(steps: &[Request]) -> usize {
    steps
        .windows(2)
        .filter(|w| {
            let collapsed = collapsed_notes(&w[1]) > collapsed_notes(&w[0]);
            let summarised = summary_in(&w[1]) != summary_in(&w[0]);
            !collapsed && !summarised && !w[1].messages.starts_with(&w[0].messages)
        })
        .count()
}

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

// INV-ctx-2
#[tokio::test]
async fn between_batches_the_history_is_left_alone() {
    // 300-char results are long enough to collapse but a single one is far
    // below a batch (10% of the window).
    let r = run(vec![300; 30], 4400, None, 0).await;
    assert!(r.summary_at.is_some(), "it got past the start of summaries");
    assert_eq!(unexplained(&r.steps), 0);
    // collapsing at every step after the start gave 6 here
    assert!(r.collapsed <= 3, "{} collapses in 30 steps", r.collapsed);
    assert!(rewrites(&r.steps) <= 4, "{}", rewrites(&r.steps));
}

/// Measured: how many steps rewrote the history, with a collapse at every
/// step (the old way) and in batches. Run with `--ignored --nocapture`.
#[ignore = "measurement"]
#[tokio::test]
async fn measure_rewrites_of_forty_steps() {
    let old = run(vec![3000; 40], 30_000, Some(0), 600).await;
    let new = run(vec![3000; 40], 30_000, None, 600).await;
    println!(
        "rewrites old={} new={} collapses old={} new={}",
        rewrites(&old.steps),
        rewrites(&new.steps),
        old.collapsed,
        new.collapsed
    );
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(12))]

    // INV-ctx-2
    #[test]
    fn collapsing_in_batches_keeps_the_history_a_prefix(
        lens in proptest::collection::vec(250usize..2500, 8..28),
    ) {
        let total: usize = lens.iter().sum();
        let r = rt().block_on(run(lens, WINDOW, None, 500));
        proptest::prop_assert_eq!(unexplained(&r.steps), 0);
        // each batch takes at least a tenth of the window; the hard limit
        // (one collapse per step it is over) is rare at this size
        let est = crate::looping::Estimator::raw(
            &[anybot_provider::Message::text(Role::User, "x".repeat(total))],
            &[],
        );
        let batch = WINDOW / 10;
        let bound = est / batch + r.steps.len() as u64 / 4 + 2;
        proptest::prop_assert!(r.collapsed as u64 <= bound, "{} > {bound}", r.collapsed);
    }

    // INV-ctx-2
    #[test]
    fn the_summary_starts_at_the_same_step_as_when_collapsing_every_step(
        lens in proptest::collection::vec(250usize..2500, 8..28),
    ) {
        let every = rt().block_on(run(lens.clone(), WINDOW, Some(0), 500));
        let batched = rt().block_on(run(lens, WINDOW, None, 500));
        proptest::prop_assert_eq!(every.summary_at, batched.summary_at);
    }
}
