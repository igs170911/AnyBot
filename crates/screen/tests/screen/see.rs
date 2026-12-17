//! Looking: the numbered elements, what changed, the picture, and when the screen is not ready.

use anybot_screen::{ACTIONS, NotReady, Status};
use serde_json::json;

use crate::support::{decode, file_of, num, open_world};

// FR-scr-1, NFR-scr-6
#[tokio::test]
async fn a_screenshot_lists_the_elements_with_numbers_and_comes_with_a_picture() {
    let w = open_world("screen-see").await;
    let out = w.shot().await;
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("第一張截圖"), "{}", out.text);
    assert!(out.text.contains("最前面的程式：calc"), "{}", out.text);
    assert!(num(&out.text, "Open files") > 0, "{}", out.text);
    assert!(out.text.contains("button「1」"), "{}", out.text);
    assert_eq!(
        out.detail.as_ref().map(|d| d["kind"].clone()),
        Some(json!("file"))
    );
    // the long side is 1280 and the file is small
    let png = file_of(&w, &out).await;
    assert!(png.len() < 1024 * 1024);
    let (pw, ph, _) = decode(&png);
    assert_eq!((pw, ph), (1280, 720));
}

// FR-scr-1
#[tokio::test]
async fn a_screenshot_is_a_temporary_file_a_sweep_removes() {
    let w = open_world("screen-temp").await;
    let out = w.shot().await;
    let id = out.detail.as_ref().and_then(|d| d["file"]["id"].as_str());
    let id = id.unwrap_or_default().to_owned();
    let row = w.setup.db.get_file(&id).await.ok().flatten();
    assert!(row.as_ref().is_some_and(|r| r.name.starts_with("screen-")));
    // a week is not over yet: it stays; with no time to keep it goes
    let week = anybot_store::TEMP_KEEP;
    assert_eq!(w.setup.db.sweep_temp_files(week).await.unwrap_or(9), 0);
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    assert_eq!(
        w.setup
            .db
            .sweep_temp_files(std::time::Duration::ZERO)
            .await
            .unwrap_or(0),
        1
    );
    assert!(w.setup.db.get_file(&id).await.ok().flatten().is_none());
}

// FR-scr-1
#[tokio::test]
async fn a_number_stays_while_the_element_is_there_and_what_changed_is_told() {
    let w = open_world("screen-numbers").await;
    let first = w.shot().await;
    let (eq, open) = (num(&first.text, "="), num(&first.text, "Open files"));
    let out = w
        .call(json!({"action": "click", "name": "Open files"}))
        .await;
    assert!(
        out.text.contains("最前面的程式從 calc 換成 files"),
        "{}",
        out.text
    );
    // the action answers in words, with what came and went and their numbers, and the new window's list (#585)
    assert!(
        out.text.contains("多了：")
            && out.text.contains("不見了：")
            && out.text.contains("] report.txt"),
        "{}",
        out.text
    );
    assert!(num(&out.text, "report.txt") > open, "{}", out.text);
    assert!(out.detail.is_none());
    w.call(json!({"action": "click", "name": "Calculator"}))
        .await;
    let back = w.shot().await;
    // the calculator is back, and its elements are new numbers: the old ones are never reused
    assert!(num(&back.text, "=") > eq, "{}", back.text);
    assert!(num(&back.text, "Open files") > open, "{}", back.text);
}

// FR-scr-2
#[tokio::test]
async fn each_bot_has_its_own_numbers() {
    let w = open_world("screen-bots").await;
    let a_first = w.shot().await;
    let other = w
        .setup
        .db
        .create_bot(anybot_store::NewBot {
            name: "第二個".into(),
            description: String::new(),
            instructions: String::new(),
            face: anybot_core::face_from_name("第二個"),
            pinned: false,
            sort: None,
            group_id: None,
        })
        .await
        .map(|b| b.id)
        .unwrap_or(0);
    let thread = w
        .setup
        .db
        .thread_for_bot(other)
        .await
        .ok()
        .flatten()
        .map_or(0, |t| t.id);
    // B looks, goes to the files window and back, which numbers new elements for B only; A looks again and still has its own numbers
    let b_first = w
        .call_as(other, thread, json!({"action": "screenshot"}))
        .await;
    assert_eq!(
        num(&a_first.text, "Open files"),
        num(&b_first.text, "Open files"),
        "{}",
        b_first.text
    );
    w.call_as(
        other,
        thread,
        json!({"action": "click", "name": "Open files"}),
    )
    .await;
    w.call_as(
        other,
        thread,
        json!({"action": "click", "name": "Calculator"}),
    )
    .await;
    let a_again = w.shot().await;
    assert_eq!(
        num(&a_first.text, "Open files"),
        num(&a_again.text, "Open files"),
        "{}",
        a_again.text
    );
    assert!(!a_again.text.contains("第一張截圖"));
}

// FR-scr-5
#[tokio::test]
async fn a_click_that_changes_nothing_is_told_so() {
    let w = open_world("screen-same").await;
    w.shot().await;
    let first = w.call(json!({"action": "click", "name": "Ready"})).await;
    assert!(!first.text.contains("沒看到任何效果"), "{}", first.text);
    let out = w.call(json!({"action": "click", "name": "Ready"})).await;
    assert!(out.text.contains("沒看到任何效果"), "{}", out.text);
    let moved = w
        .call(json!({"action": "click", "name": "Open files"}))
        .await;
    assert!(!moved.text.contains("沒看到任何效果"), "{}", moved.text);
    // a screenshot never says it
    let again = w.shot().await;
    assert!(!again.text.contains("沒看到任何效果"));
}

// FR-scr-8, FR-scr-9 (使用者 12-08: hover and long_press added; #699: menu, so thirteen)
#[test]
fn the_tool_has_thirteen_actions_and_none_of_the_removed_ones() {
    assert_eq!(
        ACTIONS,
        [
            "screenshot",
            "zoom",
            "click",
            "type",
            "key",
            "scroll",
            "drag",
            "hover",
            "long_press",
            "open_app",
            "wait",
            "menu",
            "batch"
        ]
    );
    let schema = anybot_screen::schema().to_string();
    for gone in [
        "shortcut",
        "menu_click",
        "fill_form",
        "wait_for",
        "record",
        "demo",
    ] {
        assert!(!schema.contains(gone), "{gone}");
    }
}

#[tokio::test]
async fn a_screen_that_is_not_ready_says_why_to_the_bot_and_does_nothing() {
    let w = open_world("screen-notready").await;
    w.fake.set_status(Status::NotReady(NotReady::with(
        "download_failed",
        json!({"why": "連不上"}),
    )));
    for args in [
        json!({"action": "screenshot"}),
        json!({"action": "click", "x": 1, "y": 1}),
    ] {
        let out = w.call(args).await;
        assert!(out.is_error);
        assert!(
            out.text.contains("螢幕操作還沒準備好") && out.text.contains("連不上"),
            "{}",
            out.text
        );
    }
    assert_eq!(w.fake.looks(), 0);
    assert!(w.fake.acts().is_empty());
    w.fake.set_status(Status::Ready);
    assert!(!w.shot().await.is_error);
}

#[tokio::test]
async fn a_screen_that_fails_to_look_says_so() {
    let w = open_world("screen-broken").await;
    w.fake.break_with(Some("沒有桌面"));
    let out = w.shot().await;
    assert!(
        out.is_error && out.text.contains("沒有桌面"),
        "{}",
        out.text
    );
}

// a screenshot with show=true is put into the chat like a sent file: kept, and marked for the chat to draw
#[tokio::test]
async fn a_screenshot_with_show_stays_in_the_chat_and_one_without_does_not() {
    let w = open_world("screen-show").await;
    let plain = w.call(json!({"action": "screenshot"})).await;
    assert!(
        plain
            .detail
            .as_ref()
            .is_some_and(|d| d.get("shown").is_none())
    );
    let shown = w.call(json!({"action": "screenshot", "show": true})).await;
    assert!(!shown.is_error, "{}", shown.text);
    let d = shown.detail.clone().unwrap_or_default();
    assert_eq!(
        (d["kind"].clone(), d["shown"].clone()),
        (json!("file"), json!(true))
    );
    let id = d["file"]["id"].as_str().unwrap_or_default().to_owned();
    let row = w.setup.db.get_file(&id).await.ok().flatten();
    assert!(row.is_some_and(|r| r.thread_id == Some(w.setup.thread)));
    // the same bytes were already stored as a temporary file: showing makes them stay
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let swept = w.setup.db.sweep_temp_files(std::time::Duration::ZERO).await;
    assert_eq!(swept.unwrap_or(9), 0);
    assert!(w.setup.db.get_file(&id).await.ok().flatten().is_some());
}
