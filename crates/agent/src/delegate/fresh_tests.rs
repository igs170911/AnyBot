//! Isolated sub-task delegation (`ask_bot` with `fresh: true`, `INV-ask-1`):
//! each isolated call gets a clean conversation, never leaks earlier delegated
//! context, never disturbs the default shared conversation between two Bots,
//! and keeps the same chain-depth and stop-propagation guardrails.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use anybot_provider::Request;
use serde_json::json;

use super::tests::{add_bot, last, sys};
use crate::test_support::lp::lp;
use crate::test_support::scripted::{Reply, results_in};

fn asking_fresh(bot: &str, question: &str) -> Reply {
    Reply::calls(&[(
        "a1",
        "ask_bot",
        json!({ "bot": bot, "question": question, "fresh": true }),
    )])
}

fn asking_shared(bot: &str, question: &str) -> Reply {
    Reply::calls(&[("a1", "ask_bot", json!({ "bot": bot, "question": question }))])
}

// INV-ask-1
#[tokio::test]
async fn fresh_true_isolates_context_and_preserves_shared_thread() {
    let rule = |r: &Request| {
        if sys(r).contains("你是測試") {
            let msg = last(r);
            return if msg.contains("獨立一") {
                asking_fresh("乙", "秘密代號是紅蘋果")
            } else if msg.contains("獨立二") {
                asking_fresh("乙", "我剛才說了什麼代號？")
            } else if msg.contains("共用一") {
                asking_shared("乙", "共用記憶是藍鯨")
            } else if msg.contains("共用二") {
                asking_shared("乙", "確認共用記憶")
            } else {
                Reply::text("收到")
            };
        }
        let all: String = r
            .messages
            .iter()
            .map(anybot_provider::Message::text_joined)
            .collect::<Vec<_>>()
            .join("\n");
        if all.contains("紅蘋果") && all.contains("剛才說了什麼") {
            Reply::text("洩漏了紅蘋果")
        } else if all.contains("藍鯨") && all.contains("確認共用記憶") {
            Reply::text("記得藍鯨")
        } else {
            Reply::text("乾淨脈絡")
        }
    };
    let l = lp("ask-fresh-iso", vec![], None, rule).await;
    add_bot(&l, "乙").await;

    for (cid, msg, n) in [
        ("c1", "獨立一", 1),
        ("c2", "獨立二", 2),
        ("c3", "共用一", 3),
        ("c4", "共用二", 4),
    ] {
        l.say(cid, msg).await;
        l.wait("turn.ended", n).await;
        l.idle().await;
    }

    let done = l.bodies("tool.finished").await;
    assert_eq!(done.len(), 4);
    let t_iso1 = done[0]["detail"]["thread_id"].as_i64().unwrap();
    let t_iso2 = done[1]["detail"]["thread_id"].as_i64().unwrap();
    let t_sh1 = done[2]["detail"]["thread_id"].as_i64().unwrap();
    let t_sh2 = done[3]["detail"]["thread_id"].as_i64().unwrap();

    assert_ne!(t_iso1, t_iso2, "each fresh call opens its own thread");
    assert_eq!(done[0]["detail"]["fresh"], true);
    assert_eq!(done[1]["detail"]["fresh"], true);
    assert_eq!(
        done[1]["text"], "乾淨脈絡",
        "second fresh sub-task must not see earlier secret"
    );
    assert_eq!(t_sh1, t_sh2, "shared thread still reuses one conversation");
    assert_ne!(t_sh1, t_iso1);
    assert_ne!(t_sh1, t_iso2);
    assert_eq!(
        done[3]["text"], "記得藍鯨",
        "shared thread still retains context across calls"
    );
}

// INV-ask-1
#[tokio::test]
async fn fresh_true_still_enforces_chain_limit_and_stop_propagation() {
    let chain_rule = |r: &Request| {
        let s = sys(r);
        let next = |who: &str| {
            if results_in(r) == 0 {
                asking_fresh(who, "接力")
            } else {
                Reply::text("結束")
            }
        };
        if s.contains("你是測試") {
            next("乙")
        } else if s.contains("你是乙") {
            next("丙")
        } else if s.contains("你是丙") {
            next("丁")
        } else {
            Reply::text("丁")
        }
    };
    let l = lp("ask-fresh-depth", vec![], None, chain_rule).await;
    add_bot(&l, "乙").await;
    add_bot(&l, "丙").await;
    add_bot(&l, "丁").await;
    l.say("c1", "開始").await;
    l.wait("turn.ended", 1).await;
    let b_thread = l.bodies("tool.finished").await[0]["detail"]["thread_id"]
        .as_i64()
        .unwrap();
    let b_events = l.db.thread_history(b_thread).await.unwrap();
    let c_thread = b_events
        .iter()
        .find(|e| e.data.kind == "tool.finished")
        .map(|e| serde_json::from_str::<serde_json::Value>(&e.data.body).unwrap())
        .unwrap()["detail"]["thread_id"]
        .as_i64()
        .unwrap();
    let c_refused =
        l.db.thread_history(c_thread)
            .await
            .unwrap()
            .into_iter()
            .find(|e| e.data.kind == "tool.finished")
            .map(|e| serde_json::from_str::<serde_json::Value>(&e.data.body).unwrap())
            .unwrap();
    assert_eq!(c_refused["outcome"], "failed");
    assert!(c_refused["text"].as_str().unwrap().contains("3 層"));

    // Stop propagation on a hanging fresh sub-task
    let hang_rule = |r: &Request| {
        if sys(r).contains("你是測試") {
            return if results_in(r) == 0 {
                asking_fresh("乙", "耗時工作")
            } else {
                Reply::text("完")
            };
        }
        Reply {
            hang: true,
            ..Reply::default()
        }
    };
    let l2 = lp("ask-fresh-stop", vec![], None, hang_rule).await;
    add_bot(&l2, "乙").await;
    l2.say("c1", "問").await;
    l2.wait("tool.progress", 1).await;
    let sub = l2.bodies("tool.progress").await[0]["detail"]["thread_id"]
        .as_i64()
        .unwrap();
    crate::test_support::wait_for(&l2.db, sub, "turn.started", 1).await;
    assert!(l2.agent.stop(l2.thread));
    l2.wait("turn.ended", 1).await;
    crate::test_support::wait_for(&l2.db, sub, "turn.ended", 1).await;
    for _ in 0..200 {
        if !l2.agent.is_running(sub) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(!l2.agent.is_running(sub));
}

// INV-ask-1
#[tokio::test]
async fn parallel_fresh_asks_to_same_bot_run_on_distinct_threads() {
    let seen_b = Arc::new(AtomicUsize::new(0));
    let counter = seen_b.clone();
    let rule = move |r: &Request| {
        if sys(r).contains("你是測試") {
            if results_in(r) == 0 {
                return Reply::calls(&[
                    (
                        "p1",
                        "ask_bot",
                        json!({ "bot": "乙", "question": "任務甲", "fresh": true }),
                    ),
                    (
                        "p2",
                        "ask_bot",
                        json!({ "bot": "乙", "question": "任務乙", "fresh": true }),
                    ),
                ]);
            }
            return Reply::text("兩項都好了");
        }
        counter.fetch_add(1, Ordering::SeqCst);
        let q = last(r);
        if q.contains("任務甲") {
            Reply::text("甲結果")
        } else {
            Reply::text("乙結果")
        }
    };
    let l = lp("ask-fresh-par", vec![], None, rule).await;
    add_bot(&l, "乙").await;
    l.say("c1", "平行交辦").await;
    l.wait("turn.ended", 1).await;
    let done = l.bodies("tool.finished").await;
    assert_eq!(done.len(), 2);
    assert_eq!(seen_b.load(Ordering::SeqCst), 2);
    let t1 = done[0]["detail"]["thread_id"].as_i64().unwrap();
    let t2 = done[1]["detail"]["thread_id"].as_i64().unwrap();
    assert_ne!(t1, t2, "parallel fresh calls must use distinct threads");
    let by_id = |id: &str| {
        done.iter()
            .find(|d| d["id"] == id)
            .and_then(|d| d["text"].as_str())
    };
    assert_eq!(by_id("p1"), Some("甲結果"));
    assert_eq!(by_id("p2"), Some("乙結果"));
}
