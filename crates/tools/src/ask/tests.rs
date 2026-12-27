//! Tests of the question card: asking, answering, timing out, stopping.

use std::time::Duration;

use serde_json::{Value, json};

use super::*;
use crate::test_support::{Setup, setup};

/// Wait until the thread has `n` events of `kind`.
async fn until(s: &Setup, kind: &str, n: usize) -> Vec<Value> {
    for _ in 0..200 {
        let got = s.bodies(kind).await;
        if got.len() >= n {
            return got;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no {kind}");
}

fn asking(
    q: &Questions,
    s: &Setup,
    call: &str,
    args: Value,
) -> tokio::task::JoinHandle<ToolOutput> {
    let tool = q.tool();
    let (ctx, stop) = s.ctx(call);
    tokio::spawn(async move {
        let _stop = stop;
        tool.run(args, ctx).await
    })
}

#[tokio::test]
async fn the_card_shows_the_question_and_the_answer_comes_back_as_the_result() {
    let s = setup("ask-answer", 1).await;
    let q = Questions::default();
    assert!(!q.answer(s.thread, "早".into()), "nothing is asked yet");
    let args =
        json!({ "question": "  要部署到哪裡？ ", "choices": ["正式機", " 測試機 ", "", "正式機"] });
    let run = asking(&q, &s, "a1", args);
    let card = until(&s, "loop.paused", 1).await.remove(0);
    assert_eq!(card["kind"], "ask");
    assert_eq!(card["id"], "a1");
    assert_eq!(card["question"], "要部署到哪裡？");
    assert_eq!(card["choices"], json!(["正式機", "測試機"]));
    assert!(card["deadline_ms"].as_i64().unwrap() > 0);
    assert!(
        card.get("show").is_none(),
        "a plain question opens no picture"
    );
    assert!(q.answer(s.thread, "測試機，但先備份".into()));
    let out = run.await.unwrap();
    assert_eq!(
        (out.is_error, out.text.as_str()),
        (false, "使用者回答：測試機，但先備份")
    );
    let done = until(&s, "loop.resolved", 1).await.remove(0);
    assert_eq!(
        done,
        json!({ "kind": "ask", "id": "a1", "decision": "answer" })
    );
    assert!(!q.answer(s.thread, "又一次".into()), "answered once");
}

#[tokio::test]
async fn one_question_at_a_time_per_thread() {
    let s = setup("ask-busy", 1).await;
    let q = Questions::default();
    let first = asking(&q, &s, "a1", json!({ "question": "一？" }));
    until(&s, "loop.paused", 1).await;
    let (ctx, _stop) = s.ctx("a2");
    let out = q.tool().run(json!({ "question": "二？" }), ctx).await;
    assert_eq!(
        (out.is_error, out.text.as_str()),
        (true, crate::words::ASK_BUSY)
    );
    assert!(q.answer(s.thread, "好".into()), "the first is still open");
    assert!(!first.await.unwrap().is_error);
}

#[tokio::test]
async fn nobody_answering_tells_the_model_and_closes_the_card() {
    let s = setup("ask-timeout", 1).await;
    let q = Questions::default();
    q.set_wait(Duration::from_millis(60));
    let (ctx, _stop) = s.ctx("a1");
    let out = q.tool().run(json!({ "question": "要繼續嗎？" }), ctx).await;
    assert!(
        out.is_error && out.text.contains("沒有回答"),
        "{}",
        out.text
    );
    let done = until(&s, "loop.resolved", 1).await.remove(0);
    assert_eq!(done["decision"], "timeout");
    assert!(!q.answer(s.thread, "晚了".into()));
}

#[tokio::test]
async fn stop_ends_the_wait_and_frees_the_thread() {
    let s = setup("ask-stop", 1).await;
    let q = Questions::default();
    let tool = q.tool();
    let (ctx, stop) = s.ctx("a1");
    let run = tokio::spawn(async move { tool.run(json!({ "question": "？" }), ctx).await });
    until(&s, "loop.paused", 1).await;
    stop.send_replace(true);
    let out = run.await.unwrap();
    assert_eq!(
        (out.is_error, out.text.as_str()),
        (true, crate::words::ASK_STOPPED)
    );
    assert!(!q.answer(s.thread, "晚了".into()), "nothing waits any more");
    // the turn's end closes the card; the tool writes nothing more
    assert!(s.bodies("loop.resolved").await.is_empty());
}

#[tokio::test]
async fn a_question_that_does_not_fit_is_not_shown() {
    let s = setup("ask-bad", 1).await;
    let q = Questions::default();
    let (ctx, _stop) = s.ctx("a1");
    let out = q.tool().run(json!({ "question": "  " }), ctx.clone()).await;
    assert_eq!(out.text, crate::words::ASK_EMPTY);
    let many: Vec<String> = (0..7).map(|i| format!("選項{i}")).collect();
    let out = q
        .tool()
        .run(
            json!({ "question": "選哪個？", "choices": many }),
            ctx.clone(),
        )
        .await;
    assert!(
        out.is_error && out.text.contains("最多 6 個"),
        "{}",
        out.text
    );
    let out = q.tool().run(json!({}), ctx).await;
    assert!(
        out.is_error && out.text.contains("question"),
        "{}",
        out.text
    );
    assert!(s.bodies("loop.paused").await.is_empty());
}

/// A choice is what to do when it is pressed, never the question put another way.
#[test]
fn the_model_is_told_that_choices_are_answers() {
    let schema = Questions::default().tool().schema();
    let said = schema["properties"]["choices"]["description"]
        .as_str()
        .unwrap();
    for part in ["答案或具體做法", "勿反問"] {
        assert!(said.contains(part), "missing {part} in: {said}");
    }
}

#[test]
fn one_purpose_line_and_three_to_six_notes() {
    let t = Questions::default().tool();
    assert_eq!(t.name(), "ask_user");
    assert!(!t.description().contains('\n'));
    assert!((3..=6).contains(&t.notes().len()));
    assert_eq!(t.category(), None, "every Bot may ask");
}

// FR-scr-13
#[tokio::test]
async fn a_card_closes_by_itself_when_what_it_waits_for_is_seen() {
    let s = setup("ask-seen", 1).await;
    let q = Questions::default();
    let (ctx, _stop) = s.ctx("h1");
    let seen = async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        "註冊完成".to_owned()
    };
    let got = q
        .ask_card_until(
            "請輸入驗證碼".into(),
            vec!["我完成了".into()],
            Some("browser".into()),
            ctx,
            seen,
        )
        .await;
    assert_eq!(got, Ok(("註冊完成".to_owned(), true)));
    // the card says which picture to open for the person (#670)
    let card = until(&s, "loop.paused", 1).await.remove(0);
    assert_eq!(card["show"], "browser");
    let done = until(&s, "loop.resolved", 1).await.remove(0);
    assert_eq!(
        done,
        json!({ "kind": "ask", "id": "h1", "decision": "seen" })
    );
    // nothing waits any more: an answer now goes nowhere
    assert!(!q.answer(s.thread, "我完成了".into()));
}
