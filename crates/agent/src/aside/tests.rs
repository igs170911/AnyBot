//! Tests of the side question: what it is told, that the work never notices it, and what happens when a model fails.

use std::sync::Arc;
use std::time::Duration;

use anybot_provider::{DoneReason, ErrorKind, Event, Role};
use proptest::prelude::*;
use serde_json::{Value, json};
use tokio::sync::Semaphore;
use tokio::sync::mpsc::Receiver;

use super::Exchange;
use crate::test_support::{Setup, Step, ev, setup, wait_idle};
use crate::{Error, SendMode};

async fn say(s: &Setup, id: &str, text: &str) {
    s.agent
        .send(s.thread, id.into(), text.into(), SendMode::Queue)
        .await
        .unwrap();
}

/// The thread's own title comes with its first turn: wait for it, it is asked like a side question.
async fn titled(s: &Setup) {
    let titled = |all: &[anybot_store::Event]| all.iter().any(|e| e.data.kind == "thread.titled");
    while !titled(&s.db.thread_history(s.thread).await.unwrap()) {
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}

/// The words of the answer and how it ended.
async fn read(mut rx: Receiver<Event>) -> (String, Event) {
    let mut text = String::new();
    loop {
        match rx.recv().await.expect("ends with Done or Error") {
            Event::TextDelta { text: t } => text.push_str(&t),
            end => return (text, end),
        }
    }
}

fn answered(text: &'static str) -> Vec<Step> {
    vec![Step::Text(text), Step::Usage(7, 3), Step::Done]
}

/// The calls logged for the side questions: they carry no thread, and no purpose (a title has one).
async fn logged(s: &Setup) -> Vec<Value> {
    let all = s.db.read_since(0, 10_000).await.unwrap();
    all.iter()
        .filter(|e| e.data.kind == "model.call" && e.data.thread_id.is_none())
        .map(|e| serde_json::from_str::<Value>(&e.data.body).unwrap())
        .filter(|b| b.get("purpose").is_none())
        .collect()
}

#[tokio::test]
async fn it_answers_from_the_conversation_the_notes_and_what_was_asked_before() {
    let s = setup("btw-context", 1).await;
    s.fake.script(1, vec![Step::Text("首頁改好了"), Step::Done]);
    say(&s, "c1", "把首頁改成藍色").await;
    wait_idle(&s).await;
    titled(&s).await;
    let notes = json!({ "text": "- [ ] 目標：官網改版" });
    s.db.append(ev(s.thread, None, "work.notes", &notes))
        .await
        .unwrap();
    s.fake.title_script(answered("藍色"));
    let earlier = [Exchange {
        question: "第一問".into(),
        answer: "第一答".into(),
    }];
    let rx = s
        .agent
        .aside(s.thread, &earlier, "首頁是什麼顏色？")
        .await
        .unwrap();
    let (text, end) = read(rx).await;
    assert_eq!(text, "藍色");
    assert_eq!(
        end,
        Event::Done {
            reason: DoneReason::Stop
        }
    );
    let (provider, req) = s.fake.title_calls().pop().unwrap();
    assert_eq!(provider, 1);
    assert!(req.tools.is_empty() && req.session.is_none() && req.host.is_none());
    let roles: Vec<Role> = req.messages.iter().map(|m| m.role).collect();
    assert_eq!(
        roles,
        [Role::System, Role::User, Role::Assistant, Role::User]
    );
    let said: Vec<String> = req.messages.iter().map(|m| m.text_joined()).collect();
    assert!(
        said[0].starts_with("【旁問】") && said[0].contains("你是測試"),
        "{}",
        said[0]
    );
    // a side answer has no WORK_RULES, so its own rules ask for plain words
    assert!(
        said[0].contains("說白話，不用術語，不提工具、函式、參數的名字"),
        "{}",
        said[0]
    );
    for part in [
        "把首頁改成藍色",
        "首頁改好了",
        "目標：官網改版",
        "沒有在做事",
    ] {
        assert!(said[1].contains(part), "{part}: {}", said[1]);
    }
    assert!(said[1].ends_with("旁問：第一問"));
    assert_eq!(said[2], "第一答");
    assert_eq!(said[3], "旁問：首頁是什麼顏色？");
    let calls = logged(&s).await;
    assert_eq!(calls.len(), 1);
    assert_eq!(
        (&calls[0]["input"], &calls[0]["output"]),
        (&json!(7), &json!(3))
    );
}

#[tokio::test]
async fn it_answers_while_the_bot_works_and_the_work_goes_on() {
    let s = setup("btw-running", 1).await;
    let go = Arc::new(Semaphore::new(0));
    s.fake.script(
        1,
        vec![
            Step::Text("做到一半"),
            Step::Pass(go.clone()),
            Step::Text("，做完了"),
            Step::Done,
        ],
    );
    s.fake.title_script(answered("還在做"));
    say(&s, "c1", "做一件事").await;
    let rx = s.agent.aside(s.thread, &[], "做到哪了？").await.unwrap();
    let (text, _) = tokio::time::timeout(Duration::from_secs(5), read(rx))
        .await
        .expect("does not wait for the turn");
    assert_eq!(text, "還在做");
    assert!(s.agent.active(s.thread).is_some(), "still at work");
    let (_, req) = s.fake.title_calls().pop().unwrap();
    assert!(req.messages[1].text_joined().contains("還沒做完"));
    go.add_permits(1);
    wait_idle(&s).await;
    let page = s.agent.messages(s.thread, None, 50).await.unwrap();
    let shown = serde_json::to_string(&page.items).unwrap();
    assert!(shown.contains("做到一半，做完了"), "{shown}");
    assert!(!shown.contains("做到哪了"), "{shown}");
}

#[tokio::test]
async fn the_next_model_answers_when_the_first_fails_before_a_word() {
    let s = setup("btw-fallback", 2).await;
    s.fake
        .title_script_for(1, vec![Step::Fail(ErrorKind::QuotaExceeded)]);
    s.fake.title_script_for(2, answered("備援的回答"));
    let rx = s.agent.aside(s.thread, &[], "在嗎").await.unwrap();
    assert_eq!(read(rx).await.0, "備援的回答");
    let calls = logged(&s).await;
    assert_eq!(calls[0]["error_kind"], "quota_exceeded", "{calls:?}");
    assert_eq!(calls[1]["error_kind"], Value::Null);
}

#[tokio::test]
async fn a_failure_after_the_first_words_is_told_and_nobody_starts_over() {
    let s = setup("btw-cut", 2).await;
    s.fake.title_script_for(
        1,
        vec![Step::Text("一半"), Step::Fail(ErrorKind::Unreachable)],
    );
    s.fake.title_script_for(2, answered("另一個回答"));
    let rx = s.agent.aside(s.thread, &[], "在嗎").await.unwrap();
    let (text, end) = read(rx).await;
    assert_eq!(text, "一半");
    assert!(matches!(
        end,
        Event::Error {
            kind: ErrorKind::Unreachable,
            ..
        }
    ));
    assert_eq!(logged(&s).await.len(), 1);
}

#[tokio::test]
async fn an_answer_without_a_word_is_a_failure() {
    let s = setup("btw-empty", 1).await;
    s.fake.title_script(vec![Step::Done]);
    let rx = s.agent.aside(s.thread, &[], "在嗎").await.unwrap();
    assert!(matches!(read(rx).await.1, Event::Error { .. }));
}

#[tokio::test]
async fn closing_it_stops_the_model() {
    let s = setup("btw-closed", 2).await;
    s.fake.title_script(vec![Step::Text("一"), Step::Hang]);
    let mut rx = s.agent.aside(s.thread, &[], "在嗎").await.unwrap();
    rx.recv().await.unwrap();
    drop(rx);
    for _ in 0..200 {
        if !logged(&s).await.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let calls = logged(&s).await;
    assert_eq!(calls.len(), 1, "no other model is asked");
    assert_eq!(calls[0]["error_kind"], Value::Null);
}

#[tokio::test]
async fn a_bot_without_a_model_and_an_unknown_thread_are_refused() {
    let s = setup("btw-refused", 0).await;
    let got = s.agent.aside(s.thread, &[], "在嗎").await.unwrap_err();
    assert!(matches!(
        got,
        Error::Invalid {
            code: "no_model",
            ..
        }
    ));
    let got = s.agent.aside(9_999, &[], "在嗎").await.unwrap_err();
    assert!(matches!(got, Error::NotFound));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    // INV-btw-1
    #[test]
    fn the_thread_never_knows_of_a_side_question(
        asked in prop::collection::vec("\\PC{1,12}", 1..4),
        working in any::<bool>(),
    ) {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        rt.block_on(async {
            let s = setup("inv-btw", 1).await;
            let go = Arc::new(Semaphore::new(0));
            s.fake.script(1, vec![Step::Text("好"), Step::Pass(go.clone()), Step::Done]);
            go.add_permits(1);
            say(&s, "c0", "第一句").await;
            wait_idle(&s).await;
            titled(&s).await;
            s.fake.title_script(answered("旁問的回答"));
            if working {
                say(&s, "c1", "第二句").await;
                while s.fake.calls().len() < 2 {
                    tokio::time::sleep(Duration::from_millis(2)).await;
                }
            }
            for q in &asked {
                let q = format!("旁問的問題{q}");
                read(s.agent.aside(s.thread, &[], &q).await.unwrap()).await;
            }
            prop_assert_eq!(s.agent.active(s.thread).is_some(), working);
            go.add_permits(10);
            wait_idle(&s).await;
            say(&s, "c2", "最後一句").await;
            wait_idle(&s).await;
            let history = s.db.thread_history(s.thread).await.unwrap();
            let turns = history.iter().filter(|e| e.data.kind == "turn.started").count();
            prop_assert_eq!(turns, 2 + usize::from(working));
            for e in &history {
                prop_assert!(!e.data.kind.starts_with("interject."), "{}", e.data.kind);
                prop_assert!(!e.data.body.contains("旁問的"), "{}", e.data.body);
            }
            for (_, r) in s.fake.calls() {
                let sent = r.messages.iter().map(|m| m.text_joined()).collect::<String>();
                prop_assert!(!sent.contains("旁問的"), "{sent}");
            }
            Ok(())
        })?;
    }
}
