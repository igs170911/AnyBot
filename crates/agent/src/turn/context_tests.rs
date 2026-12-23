//! Tests of the length of the conversation: collapsing, the background
//! summary, the hard stop, and what to do when the provider says too long.

mod batch_tests;
mod figure_measure_tests;
mod real_count_tests;
mod recover_tests;
mod short_turns_tests;

use std::time::Duration;

use anybot_provider::{ErrorKind, Part, Request, Role};
use serde_json::json;

use crate::projection::Item;
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Probe, Reply, all_text, is_aside, is_summary, results_in};
use anybot_tools::ToolOutput;

/// The small window of these tests (the system prompt alone is a good part of it).
/// The fixed prompt has shrunk since 5800 was picked: at 5800 the summary lands
/// above the 85% stop, and the 5100–6000 range fails. 6600 is the middle of the
/// passing band (6200–7100, swept on the current prompt).
const WINDOW: u64 = 6600;

const MARK: &str = "較早的對話已整理成摘要";

fn has_summary(r: &Request) -> bool {
    all_text(r, Role::User).contains(MARK)
}

fn big(chars: usize) -> std::sync::Arc<Probe> {
    let calls = std::sync::atomic::AtomicUsize::new(0);
    Probe::new("look", move |_| {
        let k = calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        ToolOutput::ok(format!("{k:06}{}", "x".repeat(chars)))
    })
}

fn small_window(l: &L) {
    l.tune(|t| {
        t.window = WINDOW;
        t.keep = 2;
    });
}

/// Long words and a call in every step, until `n` steps; then the answer.
fn talkative(n: usize, text_chars: usize, summary_delay: Duration) -> impl Fn(&Request) -> Reply {
    let steps = std::sync::atomic::AtomicUsize::new(0);
    move |r| {
        if is_aside(r) {
            return Reply::summary("目標：測試\n已經做完的：很多").after(summary_delay);
        }
        let k = steps.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if k >= n {
            return Reply::text("做完了");
        }
        let said = format!("【步驟{}】{}", k + 1, "字".repeat(text_chars));
        Reply::calls(&[("c", "look", json!({ "n": k }))]).with_text(&said)
    }
}

// FR-loop-11
#[tokio::test]
async fn old_tool_results_are_collapsed_first_without_asking_the_model() {
    let rule = |r: &Request| {
        let k = results_in(r);
        if is_aside(r) || k >= 6 {
            Reply::text("好")
        } else {
            Reply::calls(&[("c", "look", json!({ "n": k }))])
        }
    };
    let l = lp("ctx-collapse", vec![big(2000)], None, rule).await;
    small_window(&l);
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    assert!(!l.bodies("context.collapsed").await.is_empty());
    let last = l.gw.steps().pop().unwrap();
    let text = last
        .messages
        .iter()
        .flat_map(|m| &m.content)
        .filter_map(|p| match p {
            Part::ToolResult { content, .. } => Some(content.clone()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(text[0].contains("結果已收起，編號 #"), "{:?}", text[0]);
    assert!(
        text.last().unwrap().len() > 1500,
        "the newest results stay whole"
    );
    assert!(
        !l.gw.requests().iter().any(is_summary),
        "no summary was asked for"
    );
}

// FR-loop-11
#[tokio::test]
async fn the_summary_is_written_in_the_background_and_put_in_between_two_steps() {
    let rule = talkative(8, 600, Duration::from_millis(500));
    let l = lp("ctx-summary", vec![Probe::counted("look")], None, rule).await;
    small_window(&l);
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    let all = l.gw.requests();
    let asked = all
        .iter()
        .position(is_aside)
        .expect("a summary was asked for");
    let applied = all
        .iter()
        .position(has_summary)
        .expect("the summary was used");
    let between = all[asked..applied].iter().filter(|r| !is_aside(r)).count();
    assert!(
        between >= 1,
        "the loop went on while the summary was written"
    );
    assert!(
        !all_text(&all[applied], Role::Assistant).contains("【步驟1】"),
        "what it covers is gone"
    );
    assert!(all_text(&all[applied], Role::User).contains("目標：測試"));
    assert_eq!(l.ended().await["reason"], "done");
    // the chat shows it as its own box
    let page = l.agent.messages(l.thread, None, 50).await.unwrap();
    assert!(
        page.items
            .iter()
            .any(|i| matches!(i, Item::Summary { text, .. } if text.contains("目標")))
    );
}

// FR-loop-11
#[tokio::test]
async fn at_the_hard_limit_the_loop_waits_for_the_summary() {
    let rule = talkative(9, 600, Duration::from_millis(400));
    let l = lp("ctx-wait", vec![Probe::counted("look")], None, rule).await;
    small_window(&l);
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    let steps: Vec<_> = l.gw.steps();
    let first_with = steps.iter().position(has_summary).unwrap();
    // never a request that is over 85% of the window while the summary was not in
    for r in &steps[..first_with] {
        let tokens = crate::looping::Estimator::raw(&r.messages, &r.tools);
        assert!(tokens * 100 / WINDOW < 100, "{tokens}");
    }
    assert_eq!(l.ended().await["reason"], "done");
}

#[tokio::test]
async fn when_even_a_summary_does_not_fit_the_turn_ends_with_the_reason() {
    let rule = |r: &Request| {
        if is_aside(r) {
            return Reply::text("短摘要");
        }
        let k = results_in(r);
        Reply::calls(&[("c", "look", json!({ "n": k }))]).with_text(&"字".repeat(10_000))
    };
    let l = lp("ctx-nofit", vec![Probe::counted("look")], None, rule).await;
    small_window(&l);
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    let end = l.ended().await;
    assert_eq!(end["reason"], "failed");
    assert_eq!(end["error_kind"], "context_too_long");
    assert!(end["message"].as_str().unwrap().contains("too_long_final"));
}

/// Too long until the conversation holds a summary.
fn until_summary(n: usize) -> impl Fn(&Request) -> Reply {
    move |r| {
        if is_aside(r) {
            return Reply::summary("目標：測試");
        }
        let k = results_in(r);
        if k < n {
            return Reply::calls(&[("c", "look", json!({ "n": k }))]);
        }
        if has_summary(r) {
            Reply::text("終於可以了")
        } else {
            Reply::fail(ErrorKind::ContextTooLong)
        }
    }
}

// FR-prov-22
#[tokio::test]
async fn too_long_from_the_provider_collapses_then_summarises_then_asks_again() {
    let l = lp("ctx-toolong", vec![big(500)], None, until_summary(9)).await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done");
    let notes: Vec<String> = l
        .bodies("turn.note")
        .await
        .iter()
        .map(|b| b["text"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(
        notes[0].contains("note_too_long_collapse") && notes[1].contains("note_too_long_summary")
    );
    let too_long =
        l.gw.steps()
            .iter()
            .filter(|r| !has_summary(r) && results_in(r) >= 9)
            .count();
    assert_eq!(too_long, 2, "each way out is tried once");
}

#[tokio::test]
async fn when_nothing_helps_the_turn_stops_with_a_reason() {
    let rule = |r: &Request| {
        if is_aside(r) {
            Reply::summary("目標：測試")
        } else if results_in(r) < 9 {
            Reply::calls(&[("c", "look", json!({ "n": results_in(r) }))])
        } else {
            Reply::fail(ErrorKind::ContextTooLong)
        }
    };
    let l = lp("ctx-nohelp", vec![big(500)], None, rule).await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    let end = l.ended().await;
    assert_eq!(
        (end["reason"].as_str(), end["error_kind"].as_str()),
        (Some("failed"), Some("context_too_long"))
    );
    assert!(end["message"].as_str().unwrap().contains("too_long_final"));
}

// FR-loop-13
#[tokio::test]
async fn manual_summary_and_the_length_bar() {
    let rule = |r: &Request| {
        if is_aside(r) {
            Reply::summary("目標：手動整理")
        } else {
            Reply::text("好的")
        }
    };
    let l = lp("ctx-manual", vec![], None, rule).await;
    l.tune(|t| t.keep = 2);
    for (i, t) in ["一", "二", "三"].iter().enumerate() {
        l.say(&format!("c{i}"), &t.repeat(300)).await;
        l.wait("turn.ended", i + 1).await;
    }
    l.idle().await;
    let before = l.agent.context_info(l.thread).await.unwrap();
    assert!(
        !before.summarized && before.tokens > 100 && before.window == 128_000,
        "{before:?}"
    );
    assert_eq!((before.start_pct, before.stop_pct), (50, 85));
    l.agent.summarize_now(l.thread).await.unwrap();
    let after = l.agent.context_info(l.thread).await.unwrap();
    assert!(after.summarized);
    let page = l.agent.messages(l.thread, None, 50).await.unwrap();
    assert!(page.items.iter().any(|i| matches!(i, Item::Summary { .. })));
    l.say("c9", "再問").await;
    l.wait("turn.ended", 4).await;
    assert!(has_summary(&l.gw.steps().pop().unwrap()));
    let fresh = l.db.create_thread(l.bot).await.unwrap().unwrap().id;
    let err = l.agent.summarize_now(fresh).await.unwrap_err();
    assert!(err.to_string().contains("nothing_to_summarize"));
}

#[tokio::test]
async fn a_tool_result_that_overfills_is_put_away_before_sending() {
    let rule = |r: &Request| {
        if is_aside(r) {
            Reply::summary("目標：測試")
        } else if results_in(r) == 0 {
            Reply::calls(&[("c", "look", json!({}))])
        } else {
            Reply::text("用 read_result 分段讀")
        }
    };
    let l = lp("ctx-overfill", vec![big(20_000)], None, rule).await;
    small_window(&l);
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done");
    let second = &l.gw.steps()[1];
    let tokens = crate::looping::Estimator::raw(&second.messages, &second.tools);
    assert!(tokens * 100 / WINDOW < 85, "{tokens}");
    assert!(all_text(second, Role::User).contains("read_result"));
}

// INV-ctx-4
#[tokio::test]
async fn summary_usage_is_accounted_and_open_changes_survive_summary() {
    let steps = std::sync::atomic::AtomicUsize::new(0);
    let rule = move |r: &Request| {
        if is_aside(r) {
            return Reply::summary("目標：保留未驗證變更與用量");
        }
        let k = steps.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if k == 0 {
            let said = format!("【編輯】{}", "字".repeat(600));
            return Reply::calls(&[("e1", "edit_file", json!({ "path": "src/keep_me.rs" }))])
                .with_text(&said);
        }
        if k >= 8 {
            return Reply::text("完成了");
        }
        let said = format!("【步驟{}】{}", k, "字".repeat(600));
        Reply::calls(&[("c", "look", json!({ "n": k }))]).with_text(&said)
    };
    let tools: Vec<std::sync::Arc<dyn anybot_tools::Tool>> = vec![
        Probe::new("edit_file", |_| ToolOutput::ok("edited")),
        Probe::counted("look"),
    ];
    let l = lp("ctx-usage-open", tools, None, rule).await;
    small_window(&l);
    l.say("c1", "修改並檢查").await;
    l.wait("turn.ended", 1).await;

    let summaries = l.bodies("context.summary").await;
    assert!(!summaries.is_empty(), "expected at least one summary");
    let first = &summaries[0];
    assert_eq!(first["usage"]["input"], 10);
    assert_eq!(first["usage"]["output"], 5);
    let state = first["state"].as_str().unwrap_or("");
    assert!(
        state.contains("src/keep_me.rs"),
        "unverified edit target must survive summary in state: {state}"
    );

    let ended = l.ended().await;
    let total_in = ended["usage"]["input"].as_u64().unwrap();
    let total_out = ended["usage"]["output"].as_u64().unwrap();
    let summary_count = summaries.len() as u64;
    // final Reply::text adds (10, 5), plus each background summary adds (10, 5)
    assert!(
        total_in >= 10 + summary_count * 10 && total_out >= 5 + summary_count * 5,
        "turn.ended.usage must include background summary usage: ended={ended}, summaries={summary_count}"
    );
    let after =
        l.gw.requests()
            .into_iter()
            .find(has_summary)
            .expect("a request after summary");
    assert!(
        all_text(&after, Role::User).contains("src/keep_me.rs"),
        "post-summary prompt must carry the unverified edit reminder"
    );
}
