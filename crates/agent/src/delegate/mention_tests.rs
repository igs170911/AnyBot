//! A message that @-names a Bot is an `ask_bot` the engine makes (#449 9.2).

use anybot_provider::Request;

use super::tests::{NotBing, add_bot, sys};
use crate::test_support::lp::lp;
use crate::test_support::scripted::{Reply, results_in};

/// 測試 never asks by itself; it answers, with what came back if anything did.
fn plain(r: &Request) -> Reply {
    if sys(r).contains("你是測試") {
        return Reply::text(if results_in(r) == 0 {
            "不問"
        } else {
            "有答案"
        });
    }
    Reply::text("乙答")
}

fn model_calls_of_test_bot(l: &crate::test_support::lp::L) -> usize {
    l.gw.steps()
        .iter()
        .filter(|r| sys(r).contains("你是測試"))
        .count()
}

#[tokio::test]
async fn naming_a_bot_asks_it_before_the_model_answers() {
    let l = lp("mention-ask", vec![], None, plain).await;
    let b = add_bot(&l, "乙").await;
    l.say("c1", "@乙 一加一？").await;
    l.wait("turn.ended", 1).await;
    let done = l.bodies("tool.finished").await;
    assert_eq!(done.len(), 1, "{done:?}");
    assert_eq!(done[0]["text"], "乙答");
    let asked = done[0]["detail"]["thread_id"].as_i64().unwrap();
    let thread = l.db.get_thread(asked).await.unwrap().unwrap();
    assert_eq!((thread.bot_id, thread.title()), (b, "@測試"));
    assert_eq!(model_calls_of_test_bot(&l), 1, "one call, after the answer");
    // the same two Bots use the same conversation the next time
    l.idle().await;
    l.say("c2", "@乙 再問一次").await;
    l.wait("turn.ended", 2).await;
    let done = l.bodies("tool.finished").await;
    assert_eq!(
        done[1]["detail"]["thread_id"],
        done[0]["detail"]["thread_id"]
    );
}

#[tokio::test]
async fn a_blocked_bot_is_refused_and_the_model_is_told() {
    let gate: std::sync::Arc<dyn anybot_tools::Gate> = std::sync::Arc::new(NotBing(
        std::sync::Arc::new(anybot_tools::test_support::AllowAll),
    ));
    let l = lp("mention-blocked", vec![], Some(gate), plain).await;
    add_bot(&l, "丙").await;
    l.say("c1", "@丙 寄信").await;
    l.wait("turn.ended", 1).await;
    let done = l.bodies("tool.finished").await;
    assert_eq!(done[0]["outcome"], "denied");
    assert!(done[0]["text"].as_str().unwrap().contains("規則擋掉了"));
    assert_eq!(
        model_calls_of_test_bot(&l),
        1,
        "the model goes on from the refusal"
    );
    assert_eq!(l.ended().await["reason"], "done");
}

#[tokio::test]
async fn no_known_name_means_no_question() {
    let l = lp("mention-none", vec![], None, plain).await;
    add_bot(&l, "乙").await;
    l.say("c1", "寫信給 a@b.com 和 @沒有這隻").await;
    l.wait("turn.ended", 1).await;
    assert!(l.bodies("tool.finished").await.is_empty());
}

#[tokio::test]
async fn a_question_from_another_bot_is_not_passed_on_by_name() {
    let rule = |r: &Request| {
        if sys(r).contains("你是測試") && results_in(r) == 0 {
            return super::tests::asking("乙", "請 @丙 幫忙");
        }
        plain(r)
    };
    let l = lp("mention-chain", vec![], None, rule).await;
    add_bot(&l, "乙").await;
    add_bot(&l, "丙").await;
    l.say("c1", "問乙").await;
    l.wait("turn.ended", 1).await;
    let done = l.bodies("tool.finished").await;
    assert_eq!(done.len(), 1);
    let b_thread = done[0]["detail"]["thread_id"].as_i64().unwrap();
    let b_events = l.db.thread_history(b_thread).await.unwrap();
    assert!(b_events.iter().all(|e| e.data.kind != "tool.call"));
}
