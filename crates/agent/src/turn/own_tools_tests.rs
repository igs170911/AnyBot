//! The Bot's own tools in a real turn (#283): the question card waits for
//! the user's answer, and the work notes outlive a summary word for word.

use std::sync::Arc;

use anybot_provider::{Part, Request, Role};
use serde_json::json;

use crate::Decision;
use crate::projection::{Card, Item};
use crate::test_support::build;
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Reply, Scripted, all_text, is_aside, results_in};
use anybot_tools::{Tool, Toolbox};

/// A built-in tool by name.
fn builtin(name: &str) -> Arc<dyn Tool> {
    anybot_tools::builtin_tools()
        .into_iter()
        .find(|t| t.name() == name)
        .unwrap()
}

/// The last message's text.
fn last(r: &Request) -> String {
    r.messages
        .last()
        .map(|m| m.text_joined())
        .unwrap_or_default()
}

const PLAN: &str = "- [x] 讀 config.toml\n- [ ] 把 port 改成 8080（使用者指定）";

fn noting(r: &Request) -> Reply {
    if is_aside(r) {
        return Reply::summary("目標：改設定");
    }
    if last(r).contains("改設定") && results_in(r) == 0 {
        return Reply::calls(&[("n1", "work_notes", json!({ "notes": PLAN }))]);
    }
    Reply::text("好")
}

async fn turn(l: &L, n: usize, text: &str) {
    l.say(&format!("c{n}"), text).await;
    l.wait("turn.ended", n).await;
    while l.agent.is_running(l.thread) {
        tokio::task::yield_now().await;
    }
}

// FR-thr-1
#[tokio::test]
async fn the_work_notes_come_back_word_for_word_after_a_summary() {
    let l = lp("own-notes", vec![builtin("work_notes")], None, noting).await;
    l.tune(|t| t.keep = 2);
    turn(&l, 1, "改設定").await;
    assert_eq!(l.bodies("work.notes").await[0]["text"], PLAN);
    turn(&l, 2, &"字".repeat(200)).await;
    turn(&l, 3, &"話".repeat(200)).await;
    l.agent.summarize_now(l.thread).await.unwrap();
    turn(&l, 4, "繼續").await;
    let sent = l.gw.steps().pop().unwrap();
    let said = all_text(&sent, Role::User);
    assert_eq!(results_in(&sent), 0, "the call itself was summarised away");
    assert!(said.contains("【整理時的現況】"), "{said}");
    assert!(said.contains(PLAN), "the notes word for word: {said}");
}

/// A Bot with the real `ask_user`, answered through its toolbox.
async fn with_questions(name: &str, rule: fn(&Request) -> Reply) -> L {
    let gw = Scripted::new(rule);
    let mut tb = Toolbox::empty().with_gate(Arc::new(anybot_tools::test_support::AllowAll));
    let ask = tb.questions().tool();
    tb.register(ask);
    let (db, agent, bot, thread) = build(name, 1, gw.clone(), tb).await;
    L {
        db,
        agent,
        bot,
        thread,
        gw,
    }
}

fn asking(r: &Request) -> Reply {
    if results_in(r) == 0 {
        let q = json!({ "question": "部署到哪裡？", "choices": ["正式機", "測試機"] });
        return Reply::calls(&[("q1", "ask_user", q)]);
    }
    Reply::text("好，照你說的做")
}

async fn card_of(l: &L) -> Option<Card> {
    let page = l.agent.messages(l.thread, None, 50).await.unwrap();
    page.items.into_iter().find_map(|i| match i {
        Item::Bot { looped, .. } => looped.card,
        _ => None,
    })
}

// FR-chat-16, FR-thr-5
#[tokio::test]
async fn the_question_card_waits_and_the_answer_is_the_result() {
    let l = with_questions("own-ask", asking).await;
    l.say("c1", "幫我部署").await;
    l.wait("loop.paused", 1).await;
    let Some(Card::Ask {
        id,
        question,
        choices,
        deadline_ms,
        show,
    }) = card_of(&l).await
    else {
        panic!("no question card");
    };
    assert_eq!((id.as_str(), question.as_str()), ("q1", "部署到哪裡？"));
    assert_eq!(choices, ["正式機", "測試機"]);
    assert!(deadline_ms > 0);
    assert_eq!(show, None, "a plain question opens no picture");
    assert_eq!(l.gw.steps().len(), 1, "the turn waits");
    let rows = l
        .agent
        .list_threads(l.bot, false, None, 10, "dev")
        .await
        .unwrap();
    let mine = rows.iter().find(|r| r.thread.id == l.thread).unwrap();
    assert_eq!(
        mine.state,
        crate::ThreadState::Waiting,
        "「等你」 in the list"
    );
    assert!(
        !l.agent.decide(l.thread, Decision::Continue),
        "not a pause card"
    );
    assert!(
        l.agent
            .decide(l.thread, Decision::Answer("測試機，先備份".into()))
    );
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done");
    let second = l.gw.steps().pop().unwrap();
    let result = second
        .messages
        .iter()
        .flat_map(|m| &m.content)
        .find_map(|p| match p {
            Part::ToolResult { content, .. } => Some(content.clone()),
            _ => None,
        });
    assert_eq!(result.as_deref(), Some("使用者回答：測試機，先備份"));
    assert_eq!(card_of(&l).await, None, "the card is gone");
    assert_eq!(l.bodies("loop.resolved").await[0]["decision"], "answer");
}

#[tokio::test]
async fn stop_while_asking_ends_the_turn_and_closes_the_card() {
    let l = with_questions("own-ask-stop", asking).await;
    l.say("c1", "幫我部署").await;
    l.wait("loop.paused", 1).await;
    assert!(l.agent.stop(l.thread));
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "stopped");
    assert_eq!(card_of(&l).await, None);
    assert!(!l.agent.decide(l.thread, Decision::Answer("晚了".into())));
}

// a message written while the Bot waits at its question is the answer (it waited in the queue for the end of a turn
// that was waiting for the person: nothing went on)
#[tokio::test]
async fn a_message_written_while_the_bot_asks_answers_the_question() {
    let l = with_questions("own-ask-typed", asking).await;
    l.say("c1", "幫我部署").await;
    l.wait("loop.paused", 1).await;
    let out = l
        .agent
        .send(
            l.thread,
            "c2".into(),
            "測試機".into(),
            crate::SendMode::Queue,
        )
        .await
        .unwrap();
    assert!(!out.queued, "not left in the queue");
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done");
    let second = l.gw.steps().pop().unwrap();
    assert!(
        second.messages.iter().flat_map(|m| &m.content).any(
            |p| matches!(p, Part::ToolResult { content, .. } if content == "使用者回答：測試機")
        )
    );
    let said: Vec<String> = l
        .bodies("chat.user")
        .await
        .iter()
        .filter_map(|b| b["text"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(
        said,
        ["幫我部署", "測試機"],
        "shown as the person's message"
    );
    assert_eq!(card_of(&l).await, None);
    let left = crate::queue_of(&l.db.thread_interjections(l.thread).await.unwrap());
    assert!(left.is_empty(), "nothing waits to run again");
}

// a command typed at the card begins its own turn: 「/plan …」 is not what was asked for
#[tokio::test]
async fn a_command_written_while_the_bot_asks_is_not_the_answer() {
    let rule = |r: &Request| {
        if all_text(r, Role::User).contains("/plan") {
            return Reply::text("計畫如上。");
        }
        asking(r)
    };
    let l = with_questions("own-ask-command", rule).await;
    l.say("c1", "幫我部署").await;
    l.wait("loop.paused", 1).await;
    l.say("c2", "/plan 官網改版").await;
    l.wait("turn.ended", 2).await;
    let said = l.bodies("chat.user").await;
    assert_eq!(said[1]["text"], "/plan 官網改版");
    assert!(said[1]["interjected"].is_null(), "{said:?}");
    assert_eq!(l.bodies("turn.ended").await[0]["reason"], "stopped");
}
