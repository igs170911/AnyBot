//! `hand_over_computer`: one card that opens the right picture (the Bot's own tab or the screen), and
//! the Bot goes on by itself once that place shows the step is done (#562, #670).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anybot_tools::test_support::AcceptAll;
use anybot_tools::{BoxFuture, BrowserPage, NoBrowserPage, PermitCheck, Questions, ToolOutput};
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

/// The Bot's own tab, as words the test changes, and whether its window is in sight.
#[derive(Default)]
struct Tab(Mutex<Option<String>>, Mutex<Vec<bool>>);

impl Tab {
    fn show(&self, text: &str) {
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(text.to_owned());
    }
}

impl BrowserPage for Tab {
    fn text(&self, _thread_id: i64) -> BoxFuture<'_, Option<String>> {
        let now = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        Box::pin(async move { now })
    }

    fn in_view(&self, _thread_id: i64, shown: bool) -> BoxFuture<'_, ()> {
        self.1
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(shown);
        Box::pin(async {})
    }
}

fn handing(
    w: &crate::support::World,
    q: &Questions,
    args: Value,
) -> tokio::task::JoinHandle<ToolOutput> {
    handing_with(w, q, args, Arc::new(NoBrowserPage))
}

fn handing_with(
    w: &crate::support::World,
    q: &Questions,
    args: Value,
    page: Arc<dyn BrowserPage>,
) -> tokio::task::JoinHandle<ToolOutput> {
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let tool = w.screen.hand_over_tools(q.clone(), page, &check).remove(0);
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
    // the Bot last worked on the screen: the card opens this computer's screen (#670)
    assert_eq!(card["show"], format!("screen:{}", anybot_store::HOST_ID));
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

// #670: a captcha in the Bot's own browser opens that tab for the person, and the tab is watched
#[tokio::test]
async fn a_step_in_the_bots_own_tab_opens_the_tab_and_is_watched_there() {
    let w = open_world("screen-hand-tab").await;
    let tab = Arc::new(Tab::default());
    tab.show("請完成驗證，確認你是真人");
    let q = Questions::default();
    let args = json!({"instruction": "搜尋網站跳出驗證，請完成驗證", "where": "browser", "done_when": "搜尋結果"});
    let run = handing_with(&w, &q, args, tab.clone());
    card_shown(&w).await;
    let card = w.setup.bodies("loop.paused").await.remove(0);
    assert_eq!(card["show"], "browser");
    // on a Mac its window comes into sight while the person works
    assert_eq!(*tab.1.lock().unwrap(), [true]);
    // the person solves it: the page now shows the results
    tab.show("DuckDuckGo 搜尋結果\n第一筆");
    let out = run.await.unwrap();
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("出現了「搜尋結果」"), "{}", out.text);
    // the page as it is now comes with it, not a picture of the screen
    assert!(
        out.text.contains("第一筆") && out.detail.is_none(),
        "{}",
        out.text
    );
}

// #670: with no place named, the card opens where the Bot acted last
#[tokio::test]
async fn with_no_place_named_the_card_opens_where_the_bot_acted_last() {
    let w = open_world("screen-hand-last").await;
    let body = r#"{"id":"b1","name":"browser","args":{"action":"open"}}"#;
    let mut e = anybot_store::NewEvent::new("tool.call", "bot", body.to_owned());
    e.thread_id = Some(w.setup.thread);
    w.setup.db.append(e).await.unwrap();
    let q = Questions::default();
    let run = handing(&w, &q, json!({"instruction": "請登入"}));
    card_shown(&w).await;
    let card = w.setup.bodies("loop.paused").await.remove(0);
    assert_eq!(card["show"], "browser");
    assert!(q.answer(w.setup.thread, "我完成了".into()));
    let out = run.await.unwrap();
    assert!(out.text.contains("我完成了"), "{}", out.text);
}

/// Note that the Bot last used the screen of machine `m`.
async fn used_machine(w: &crate::support::World, m: &str) {
    let body =
        json!({"id": "c1", "name": "computer", "args": {"action": "screenshot", "machine": m}});
    let mut e = anybot_store::NewEvent::new("tool.call", "bot", body.to_string());
    e.thread_id = Some(w.setup.thread);
    assert!(w.setup.db.append(e).await.is_ok());
}

// FR-scr-13: another machine's screen is not read from here, so only the person's button says the step is done
#[tokio::test]
async fn a_step_on_another_machine_waits_for_the_person_and_brings_no_picture_of_this_one() {
    let w = open_world("screen-hand-other").await;
    used_machine(&w, "2").await;
    let q = Questions::default();
    let run = handing(
        &w,
        &q,
        json!({"instruction": "請登入", "where": "screen", "done_when": "report.txt"}),
    );
    card_shown(&w).await;
    let card = w.setup.bodies("loop.paused").await.remove(0);
    assert_eq!(card["show"], "screen:2");
    // this computer shows what was waited for, which says nothing of the other one
    w.fake.show("files");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(!run.is_finished());
    assert!(q.answer(w.setup.thread, "我完成了".into()));
    let out = run.await.unwrap();
    assert!(!out.is_error && out.detail.is_none(), "{}", out.text);
}

// FR-scr-13
#[tokio::test]
async fn a_screen_that_went_away_while_the_person_worked_still_gives_their_answer() {
    let w = open_world("screen-hand-gone").await;
    w.shot().await;
    let q = Questions::default();
    let args = json!({"instruction": "請登入", "where": "screen", "done_when": "report.txt"});
    let run = handing(&w, &q, args);
    card_shown(&w).await;
    w.fake.break_with(Some("the screen is gone"));
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(!run.is_finished());
    assert!(q.answer(w.setup.thread, "我完成了".into()));
    let out = run.await.unwrap();
    assert!(!out.is_error && out.detail.is_none(), "{}", out.text);
    assert!(out.text.contains("我完成了"), "{}", out.text);
}

// FR-scr-13: a rule that forbids looking at the program in front holds for the look after the step too
#[tokio::test]
async fn a_look_the_rules_forbid_is_not_taken_when_the_person_is_done() {
    let w = crate::support::world("screen-hand-forbidden").await;
    *w.judge.deny.lock().unwrap() = Some("不准看".into());
    let q = Questions::default();
    let run = handing(&w, &q, json!({"instruction": "請登入", "where": "screen"}));
    card_shown(&w).await;
    assert!(q.answer(w.setup.thread, "我完成了".into()));
    let out = run.await.unwrap();
    assert!(!out.is_error && out.detail.is_none(), "{}", out.text);
}
