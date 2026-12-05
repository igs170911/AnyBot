//! `hand_over_computer`: one card, and the Bot goes on by itself once the screen shows the step is done (#562).

use std::sync::Arc;
use std::time::Duration;

use anybot_tools::test_support::AcceptAll;
use anybot_tools::{PermitCheck, Questions, ToolOutput};
use serde_json::{Value, json};

use crate::support::open_world;

async fn card_shown(w: &crate::support::World) {
    for _ in 0..300 {
        if !w.setup.bodies("loop.paused").await.is_empty() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    unreachable!("no card");
}

fn handing(
    w: &crate::support::World,
    q: &Questions,
    args: Value,
) -> tokio::task::JoinHandle<ToolOutput> {
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let tool = w.screen.hand_over_tools(q.clone(), &check).remove(0);
    let (ctx, stop) = w.setup.ctx("h1");
    tokio::spawn(async move {
        let _stop = stop;
        tool.run(args, ctx).await
    })
}

// FR-scr-13
#[tokio::test]
async fn the_card_closes_by_itself_when_the_screen_shows_the_step_is_done() {
    let w = open_world("screen-hand-seen").await;
    w.shot().await;
    let q = Questions::default();
    let run = handing(
        &w,
        &q,
        json!({"instruction": "請輸入驗證碼", "done_when": "註冊完成或report.txt"}),
    );
    card_shown(&w).await;
    let card = w.setup.bodies("loop.paused").await.remove(0);
    assert_eq!(card["question"], "請輸入驗證碼");
    assert_eq!(card["choices"], json!(["我完成了", "跳過"]));
    // the person does the step; the next page shows what the Bot said it would
    w.fake.show("files");
    let out = run.await.unwrap();
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("出現了「report.txt」"), "{}", out.text);
    // the screen as it is now comes with it: the Bot needs no other look
    assert!(out.detail.is_some());
    let done = w.setup.bodies("loop.resolved").await.remove(0);
    assert_eq!(done["decision"], "seen");
}

// FR-scr-13
#[tokio::test]
async fn skipping_says_not_to_ask_again_and_a_typed_answer_is_followed() {
    let w = open_world("screen-hand-skip").await;
    w.shot().await;
    let q = Questions::default();
    let run = handing(&w, &q, json!({"instruction": "請登入"}));
    card_shown(&w).await;
    assert!(q.answer(w.setup.thread, "跳過".into()));
    let out = run.await.unwrap();
    assert!(out.text.contains("不要再要求同一件事"), "{}", out.text);
    let w = open_world("screen-hand-said").await;
    w.shot().await;
    let run = handing(&w, &q, json!({"instruction": "請登入"}));
    card_shown(&w).await;
    assert!(q.answer(w.setup.thread, "用另一個帳號".into()));
    let out = run.await.unwrap();
    assert!(
        out.text.contains("用另一個帳號") && out.detail.is_some(),
        "{}",
        out.text
    );
    // no instruction: nothing is asked
    let out = handing(&w, &q, json!({})).await.unwrap();
    assert!(out.is_error);
}
