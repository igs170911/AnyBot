//! Tests of what a turn with an open goal is told when its model stops: the next step, how long it has gone,
//! the hand-it-back warning, and the change of method before the person is asked.

use std::sync::Arc;

use anybot_provider::Request;
use serde_json::{Value, json};

use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Probe, Reply, results_in};

fn notes_tool() -> Arc<dyn anybot_tools::Tool> {
    anybot_tools::builtin_tools()
        .into_iter()
        .find(|t| t.name() == "work_notes")
        .unwrap()
}

const NOTES: &str = "- [ ] 目標：兩邊簡介都改好\n- [ ] 驗收：IG 頁面截圖上是新簡介\n不做：不改頭像\n- [x] 改 IG\n- [ ] 改 FB";

/// A Bot that writes the notes, then always stops with `said`.
async fn stops_with(name: &str, said: &'static str) -> L {
    let rule = move |r: &Request| match results_in(r) {
        0 => Reply::calls(&[("n1", "work_notes", json!({ "notes": NOTES }))]),
        _ => Reply::text(said),
    };
    let l = lp(name, vec![notes_tool(), Probe::ok("act")], None, rule).await;
    l.say("c1", "/goal 兩邊簡介都改好").await;
    l.wait("loop.paused", 1).await;
    l
}

fn texts(hints: &[Value]) -> Vec<String> {
    hints
        .iter()
        .map(|h| h["text"].as_str().unwrap_or_default().to_owned())
        .collect()
}

#[tokio::test]
async fn the_nudge_names_the_next_step_and_how_long_it_has_gone() {
    let l = stops_with("goal-nudge", "IG 改好了。").await;
    let hints = texts(&l.bodies("loop.hint").await);
    assert!(
        hints[0].contains("目標還沒達成：兩邊簡介都改好"),
        "{hints:?}"
    );
    assert!(hints[0].contains("下一步：改 FB"), "{hints:?}");
    assert!(hints[0].contains("第 1 次提醒") && hints[0].contains("秒"));
    assert!(hints[1].contains("第 2 次提醒"));
}

#[tokio::test]
async fn handing_the_work_back_is_answered_with_do_it_yourself() {
    let l = stops_with(
        "goal-bail",
        "IG 改好了。\n\nFB 那邊麻煩你自己登入改一下，先到這裡。",
    )
    .await;
    let hints = texts(&l.bodies("loop.hint").await);
    assert!(hints[0].starts_with("【不要交回去】"), "{hints:?}");
    assert!(!hints[0].contains("下一步"));
}

#[tokio::test]
async fn before_the_person_is_asked_the_model_is_told_to_change_its_method() {
    let l = stops_with("goal-change", "還沒好。").await;
    let hints = texts(&l.bodies("loop.hint").await);
    let n = super::GOAL_IDLE as usize;
    assert_eq!(hints.len(), n, "{hints:?}");
    assert!(hints[n - 1].starts_with("【換方法】"), "{hints:?}");
    assert!(hints[..n - 1].iter().all(|h| !h.contains("【換方法】")));
    let paused = l.bodies("loop.paused").await;
    assert_eq!(paused[0]["kind"], "stuck");
}
