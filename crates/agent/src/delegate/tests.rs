//! `ask_bot` in real turns: a Bot asks another one, which answers in its own conversation.

use std::time::Duration;

use anybot_provider::{ErrorKind, Request};
use anybot_store::{Bot, NewBot};
use anybot_tools::BoxFuture;
use serde_json::{Value, json};

use super::{MAX_CHAIN, pick, result_of};
use crate::projection::{Item, Status, project};
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Reply, results_in};

pub(super) fn sys(r: &Request) -> String {
    r.messages
        .first()
        .map(anybot_provider::Message::text_joined)
        .unwrap_or_default()
}

pub(super) fn last(r: &Request) -> String {
    r.messages
        .last()
        .map(anybot_provider::Message::text_joined)
        .unwrap_or_default()
}

pub(super) fn asking(bot: &str, question: &str) -> Reply {
    let args = json!({ "bot": bot, "question": question });
    Reply::calls(&[("a1", "ask_bot", args)])
}

/// 測試 asks 乙; 乙 answers 二.
fn simple(r: &Request) -> Reply {
    let s = sys(r);
    if s.contains("你是測試") {
        return if results_in(r) == 0 {
            asking("乙", "一加一？")
        } else {
            Reply::text("乙說完了")
        };
    }
    Reply::text("二")
}

/// Another Bot with the models of the first one; returns its id.
pub(super) async fn add_bot(l: &L, name: &str) -> i64 {
    let bot =
        l.db.create_bot(NewBot {
            name: name.into(),
            description: String::new(),
            instructions: format!("你是{name}"),
            face: anybot_core::face_from_name(name),
            pinned: false,
            sort: None,
            group_id: None,
        })
        .await
        .unwrap()
        .id;
    let models = l.db.get_bot_models(l.bot).await.unwrap();
    l.db.set_bot_models(bot, models).await.unwrap();
    bot
}

/// The conversation `ask_bot` opened, from the finished step's link.
async fn asked_thread(l: &L) -> i64 {
    let done = l.bodies("tool.finished").await;
    done[0]["detail"]["thread_id"].as_i64().unwrap()
}

async fn wait_ended(l: &L, thread: i64) {
    crate::test_support::wait_for(&l.db, thread, "turn.ended", 1).await;
}

// FR-ask-1
// FR-ask-2
// FR-ask-3
// NFR-ask-1
#[tokio::test]
async fn the_question_is_answered_in_a_new_conversation_and_the_answer_comes_back() {
    let l = lp("ask-simple", vec![], None, simple).await;
    let b = add_bot(&l, "乙").await;
    // 測試 holds its Bot's only place while it waits; 乙 has its own
    l.tune(|t| t.max_threads = 1);
    l.say("c1", "問問乙").await;
    l.wait("turn.ended", 1).await;
    let finished = l.bodies("tool.finished").await;
    assert_eq!(finished[0]["outcome"], "done", "{finished:?}");
    assert_eq!(finished[0]["text"], "二", "only the answer comes back");
    assert_eq!(finished[0]["detail"]["kind"], "asked_bot");
    assert_eq!(finished[0]["detail"]["bot_id"], b);
    let thread = asked_thread(&l).await;
    assert_ne!(thread, l.thread, "a new conversation");
    let events = l.db.thread_history(thread).await.unwrap();
    let first: Value = serde_json::from_str(&events[0].data.body).unwrap();
    assert_eq!(first["text"], "一加一？");
    assert_eq!(first["asked_by"]["bot_id"], l.bot);
    assert_eq!(first["asked_by"]["thread_id"], l.thread);
    assert_eq!(first["asked_by"]["turn_id"], 1);
    // the link back is in the projection the chat draws
    let items = project(&events);
    assert!(matches!(&items[0], Item::User { asked_by: Some(a), .. }
        if a.bot_id == l.bot && a.name == "測試" && a.thread_id == l.thread));
    // 乙 is told who asks, and 測試's own conversation is not handed over
    let seen = l.gw.steps();
    let to_b = seen.iter().find(|r| sys(r).contains("你是乙")).unwrap();
    assert!(last(to_b).contains("測試 問你：一加一？"), "{}", last(to_b));
    assert!(!last(to_b).contains("問問乙"));
}

// FR-ask-7
#[tokio::test]
async fn what_the_asked_bot_does_is_written_under_its_own_name() {
    let l = lp("ask-usage", vec![], None, simple).await;
    let b = add_bot(&l, "乙").await;
    l.say("c1", "問問乙").await;
    l.wait("turn.ended", 1).await;
    let thread = asked_thread(&l).await;
    wait_ended(&l, thread).await;
    let events = l.db.thread_history(thread).await.unwrap();
    assert!(events.iter().all(|e| e.data.bot_id == Some(b)));
    assert!(events.iter().any(|e| e.data.kind == "turn.ended"));
    let finished = l.bodies("tool.finished").await;
    assert!(finished[0]["duration_ms"].is_u64(), "how long it waited");
    // the asking conversation has none of the other Bot's events
    let mine = l.events().await;
    assert!(mine.iter().all(|e| e.data.bot_id == Some(l.bot)));
}

/// 測試 asks 乙, 乙 asks 丙, 丙 asks 丁.
fn chain(r: &Request) -> Reply {
    let s = sys(r);
    let next = |who: &str| {
        if results_in(r) == 0 {
            asking(who, "接著做")
        } else {
            Reply::text("好了")
        }
    };
    if s.contains("你是測試") {
        next("乙")
    } else if s.contains("你是乙") {
        next("丙")
    } else if s.contains("你是丙") {
        next("丁")
    } else {
        Reply::text("丁做了")
    }
}

// FR-ask-5
#[tokio::test]
async fn a_chain_has_three_bots_at_most() {
    let l = lp("ask-depth", vec![], None, chain).await;
    let (b, c) = (add_bot(&l, "乙").await, add_bot(&l, "丙").await);
    add_bot(&l, "丁").await;
    l.say("c1", "開始").await;
    l.wait("turn.ended", 1).await;
    let to_b = asked_thread(&l).await;
    let b_events = l.db.thread_history(to_b).await.unwrap();
    let c_thread = b_events
        .iter()
        .filter(|e| e.data.kind == "tool.finished")
        .map(|e| serde_json::from_str::<Value>(&e.data.body).unwrap())
        .next()
        .unwrap()["detail"]["thread_id"]
        .as_i64()
        .unwrap();
    let c_events = l.db.thread_history(c_thread).await.unwrap();
    let first: Value = serde_json::from_str(&c_events[0].data.body).unwrap();
    assert_eq!(first["asked_by"]["chain"], json!([l.bot, b]));
    let refused = c_events
        .iter()
        .find(|e| e.data.kind == "tool.finished")
        .map(|e| serde_json::from_str::<Value>(&e.data.body).unwrap())
        .unwrap();
    assert_eq!(refused["outcome"], "failed", "丙 may not ask 丁: {refused}");
    assert!(refused["text"].as_str().unwrap().contains("3 層"));
    assert!(c_events.iter().all(|e| e.data.bot_id == Some(c)));
    assert_eq!(MAX_CHAIN, 3);
}

/// 測試 asks itself when told to, else 乙, which asks 測試 back.
fn circle(r: &Request) -> Reply {
    if results_in(r) > 0 {
        return Reply::text("好了");
    }
    if sys(r).contains("你是測試") {
        let me = last(r).contains("自己");
        asking(if me { "測試" } else { "乙" }, "幫我")
    } else {
        asking("測試", "繞回去")
    }
}

// FR-ask-5
#[tokio::test]
async fn a_bot_cannot_ask_itself() {
    let l = lp("ask-self", vec![], None, circle).await;
    add_bot(&l, "乙").await;
    l.say("c1", "問自己").await;
    l.wait("turn.ended", 1).await;
    let own = l.bodies("tool.finished").await;
    assert_eq!(own[0]["outcome"], "failed");
    assert!(own[0]["text"].as_str().unwrap().contains("不能找自己"));
}

// FR-ask-5
#[tokio::test]
async fn a_bot_cannot_ask_one_already_on_the_chain() {
    let l = lp("ask-back", vec![], None, circle).await;
    add_bot(&l, "乙").await;
    l.say("c1", "問乙").await;
    l.wait("turn.ended", 1).await;
    let to_b = asked_thread(&l).await;
    let b_events = l.db.thread_history(to_b).await.unwrap();
    let back = b_events
        .iter()
        .find(|e| e.data.kind == "tool.finished")
        .map(|e| serde_json::from_str::<Value>(&e.data.body).unwrap())
        .unwrap();
    assert_eq!(back["outcome"], "failed");
    assert!(back["text"].as_str().unwrap().contains("已經在"));
}

fn hanging(r: &Request) -> Reply {
    if sys(r).contains("你是測試") {
        return simple(r);
    }
    Reply {
        hang: true,
        ..Reply::default()
    }
}

// FR-ask-5
#[tokio::test]
async fn stopping_the_asking_bot_stops_the_asked_one() {
    let l = lp("ask-stop", vec![], None, hanging).await;
    add_bot(&l, "乙").await;
    l.say("c1", "問問乙").await;
    l.wait("tool.progress", 1).await;
    let link = l.bodies("tool.progress").await;
    let b_thread = link[0]["detail"]["thread_id"].as_i64().unwrap();
    crate::test_support::wait_for(&l.db, b_thread, "turn.started", 1).await;
    assert!(l.agent.is_running(b_thread));
    assert!(l.agent.stop(l.thread));
    l.wait("turn.ended", 1).await;
    wait_ended(&l, b_thread).await;
    assert_eq!(
        l.ended().await["reason"],
        "stopped",
        "the asking turn stopped"
    );
    for _ in 0..200 {
        if !l.agent.is_running(b_thread) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(!l.agent.is_running(b_thread), "the asked one stopped too");
    let b_events = l.db.thread_history(b_thread).await.unwrap();
    let ended = b_events
        .iter()
        .rev()
        .find(|e| e.data.kind == "turn.ended")
        .unwrap();
    assert!(ended.data.body.contains("stopped"));
}

fn failing(r: &Request) -> Reply {
    if sys(r).contains("你是測試") {
        return simple(r);
    }
    Reply::fail(ErrorKind::AuthInvalid)
}

// FR-ask-5
#[tokio::test]
async fn when_the_asked_bot_fails_the_asking_one_is_told_and_goes_on() {
    let l = lp("ask-fail", vec![], None, failing).await;
    add_bot(&l, "乙").await;
    l.say("c1", "問問乙").await;
    l.wait("turn.ended", 1).await;
    let done = l.bodies("tool.finished").await;
    assert_eq!(done[0]["outcome"], "failed");
    assert!(done[0]["text"].as_str().unwrap().contains("沒能回答"));
    let items = project(&l.events().await);
    let Some(Item::Bot { text, status, .. }) = items.last() else {
        unreachable!("the asking Bot answered");
    };
    assert_eq!((*status, text.as_str()), (Status::Done, "乙說完了"));
}

fn bot(id: i64, name: &str, kind: &str) -> Bot {
    Bot {
        id,
        name: name.into(),
        description: String::new(),
        instructions: String::new(),
        face: anybot_core::face_from_name(name),
        pinned: false,
        sort: 0,
        created_ms: 0,
        deleted_ms: None,
        group_id: None,
        kind: kind.into(),
    }
}

// FR-ask-8
#[test]
fn only_bots_can_be_asked_by_name_ignoring_case() {
    let bots = [
        bot(1, "A", "bot"),
        bot(2, "Writer", "bot"),
        bot(3, "Team", "group"),
    ];
    assert_eq!(pick(&bots, &[1], " writer ").unwrap().id, 2);
    let no_group = pick(&bots, &[1], "team").unwrap_err();
    assert!(
        no_group.contains("Writer") && !no_group.contains("Team"),
        "{no_group}"
    );
    assert!(pick(&bots, &[1], "A").unwrap_err().contains("自己"));
    assert!(
        pick(&bots, &[2, 1], "writer")
            .unwrap_err()
            .contains("已經在")
    );
    assert!(
        pick(&bots, &[3, 4, 1], "writer")
            .unwrap_err()
            .contains("層")
    );
}

#[test]
fn a_result_says_why_there_is_no_answer() {
    assert!(result_of("乙", &[]).is_error);
}

/// A gate that lets everything through except asking the Bot called 丙.
pub(super) struct NotBing(pub(super) std::sync::Arc<dyn anybot_tools::Gate>);

impl anybot_tools::Gate for NotBing {
    fn check<'a>(
        &'a self,
        call: &'a anybot_tools::GateCall,
    ) -> BoxFuture<'a, anybot_tools::Verdict> {
        if call.tool == "ask_bot" && call.args["bot"] == "丙" {
            let no = anybot_tools::Verdict::Deny("規則擋掉了".into());
            return Box::pin(async move { no });
        }
        self.0.check(call)
    }
    fn would_block<'a>(&'a self, call: &'a anybot_tools::GateCall) -> BoxFuture<'a, bool> {
        let blocked = call.args["bot"] == "丙";
        Box::pin(async move { blocked })
    }
}

async fn describe(l: &L, name: &str, about: &str) {
    let b = l.db.list_bots(false).await.unwrap();
    let id = b.iter().find(|b| b.name == name).unwrap().id;
    let mut n = NewBot {
        name: name.into(),
        description: about.into(),
        instructions: format!("你是{name}"),
        face: anybot_core::face_from_name(name),
        pinned: false,
        sort: None,
        group_id: None,
    };
    n.description = about.into();
    l.db.update_bot(id, n).await.unwrap();
}

// FR-ask-6
#[tokio::test]
async fn the_prompt_lists_the_bots_that_can_be_asked_with_what_they_do() {
    let gate: std::sync::Arc<dyn anybot_tools::Gate> = std::sync::Arc::new(NotBing(
        std::sync::Arc::new(anybot_tools::test_support::AllowAll),
    ));
    let l = lp("ask-list", vec![], Some(gate), simple).await;
    add_bot(&l, "乙").await;
    add_bot(&l, "丙").await;
    add_bot(&l, "丁").await;
    describe(&l, "乙", "查資料、整理來源").await;
    l.say("c1", "問問乙").await;
    l.wait("turn.ended", 1).await;
    let seen = l.gw.steps();
    let system = sys(seen.iter().find(|r| sys(r).contains("你是測試")).unwrap());
    assert!(system.contains("【可以找的 Bot】"), "{system}");
    assert!(
        system.contains("乙: 查資料、整理來源"),
        "with its description"
    );
    assert!(system.contains("\n丁"), "a Bot without one is only a name");
    assert!(!system.contains("丙"), "a blocked Bot is not listed");
    assert!(!system.contains("測試:"), "not itself");
}

// FR-ask-4
#[tokio::test]
async fn a_blocked_bot_cannot_be_asked_and_the_asking_bot_is_told_why() {
    let gate: std::sync::Arc<dyn anybot_tools::Gate> = std::sync::Arc::new(NotBing(
        std::sync::Arc::new(anybot_tools::test_support::AllowAll),
    ));
    let rule = |r: &Request| {
        if results_in(r) == 0 {
            asking("丙", "寄信")
        } else {
            Reply::text("算了")
        }
    };
    let l = lp("ask-blocked", vec![], Some(gate), rule).await;
    add_bot(&l, "丙").await;
    l.say("c1", "找丙").await;
    l.wait("turn.ended", 1).await;
    let done = l.bodies("tool.finished").await;
    assert_eq!(done[0]["outcome"], "denied");
    assert!(done[0]["text"].as_str().unwrap().contains("規則擋掉了"));
}
