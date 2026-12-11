//! click, hover, type, press, select, scroll and dialog through the `browser` tool (FR-br-5 to FR-br-7).

use serde_json::json;

use super::common::{Call, Site, browser_or_skip};

async fn start(name: &str, page: &str) -> Option<(Call, Site)> {
    let exe = browser_or_skip(name)?;
    let c = Call::new(name, exe).await;
    let site = Site::start().await;
    let out = c
        .run(json!({"action": "open", "url": site.url(page)}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    Some((c, site))
}

// FR-br-5, FR-br-6
#[tokio::test]
async fn read_then_click_by_number_and_by_text_reports_what_changed() {
    let Some((c, _site)) = start("click_report", "form.html").await else {
        return;
    };
    let read = c
        .run(json!({"action": "read", "mode": "elements"}))
        .await
        .text;
    assert!(read.contains("「Save」"), "{read}");
    let save = read
        .lines()
        .find(|l| l.contains("「Save」"))
        .and_then(|l| l.trim_start().strip_prefix('['))
        .and_then(|l| l.split(']').next())
        .and_then(|n| n.parse::<u64>().ok())
        .unwrap_or(0);
    let out = c.run(json!({"action": "click", "id": save})).await;
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("Thanks old"), "{}", out.text);
    let out = c.run(json!({"action": "click", "text": "付款"})).await;
    assert!(out.text.contains("Paid"), "{}", out.text);
    let out = c.run(json!({"action": "click", "id": 9999})).await;
    assert!(out.is_error && out.text.contains("9999"), "{}", out.text);
    c.end().await;
}

// FR-br-7
#[tokio::test]
async fn type_clears_first_and_says_what_the_field_holds_now() {
    let Some((c, _site)) = start("type_clear", "form.html").await else {
        return;
    };
    let out = c
        .run(json!({"action": "type", "text": "Name", "value": "Ann"}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("現在是「Ann」"), "{}", out.text);
    let out = c
        .run(json!({"action": "type", "text": "Name", "value": "-X", "clear": false}))
        .await;
    assert!(out.text.contains("現在是「Ann-X」"), "{}", out.text);
    let out = c
        .run(json!({"action": "type", "text": "Message", "value": "a\nb"}))
        .await;
    assert!(
        out.text.contains("a b") || out.text.contains("a\nb"),
        "{}",
        out.text
    );
    let out = c
        .run(json!({"action": "type", "text": "Save", "value": "x"}))
        .await;
    assert!(out.is_error, "{}", out.text);
    c.end().await;
}

// FR-br-7
#[tokio::test]
async fn a_secret_field_is_never_echoed_back() {
    let Some((c, _site)) = start("type_secret", "password.html").await else {
        return;
    };
    c.run(json!({"action": "read", "mode": "elements"})).await;
    let out = c
        .run(json!({"action": "type", "id": 2, "value": "hunter2"}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    assert!(!out.text.contains("hunter2"), "{}", out.text);
    assert!(out.text.contains("已填"), "{}", out.text);
    c.end().await;
}

// FR-br-6
#[tokio::test]
async fn hover_press_select_and_scroll_work() {
    let Some((c, _site)) = start("hover_press", "form.html").await else {
        return;
    };
    let out = c.run(json!({"action": "hover", "text": "Hover me"})).await;
    assert!(out.text.contains("Hovered"), "{}", out.text);
    c.run(json!({"action": "click", "text": "Message"})).await;
    let out = c
        .run(json!({"action": "press", "key": "Enter", "text": "Message"}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    let out = c.run(json!({"action": "press", "key": "NoSuchKey"})).await;
    assert!(out.is_error, "{}", out.text);
    let out = c
        .run(json!({"action": "select", "text": "Color", "value": "Blue"}))
        .await;
    assert!(!out.is_error && out.text.contains("Blue"), "{}", out.text);
    let out = c
        .run(json!({"action": "select", "text": "Color", "value": "Green"}))
        .await;
    assert!(out.is_error && out.text.contains("Red"), "{}", out.text);
    c.end().await;
}

// FR-br-6
#[tokio::test]
async fn scroll_moves_down_and_back_to_the_top() {
    let Some((c, _site)) = start("scroll", "long.html").await else {
        return;
    };
    let out = c
        .run(json!({"action": "scroll", "direction": "bottom"}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    let y = c.page().await.evaluate("window.scrollY").await;
    assert!(y.is_ok_and(|v| v.as_f64().unwrap_or(0.0) > 100.0));
    c.run(json!({"action": "scroll", "direction": "top"})).await;
    let y = c.page().await.evaluate("window.scrollY").await;
    assert!(y.is_ok_and(|v| v.as_f64() == Some(0.0)));
    c.end().await;
}

// FR-br-6
#[tokio::test]
async fn a_dialog_blocks_other_steps_until_it_is_answered() {
    let Some((c, _site)) = start("dialog", "dialog.html").await else {
        return;
    };
    let out = c.run(json!({"action": "click", "text": "Ask"})).await;
    assert!(out.text.contains("Really?"), "{}", out.text);
    let out = c.run(json!({"action": "read"})).await;
    assert!(out.is_error && out.text.contains("dialog"), "{}", out.text);
    let out = c.run(json!({"action": "dialog", "accept": true})).await;
    assert!(!out.is_error && out.text.contains("Yes"), "{}", out.text);
    let out = c.run(json!({"action": "dialog"})).await;
    assert!(out.is_error, "{}", out.text);
    c.end().await;
}

// #696 (after ab2): open answers like read, wait waits for words, keys take modifiers
#[tokio::test]
async fn open_shows_the_page_wait_finds_words_and_ctrl_a_selects_all() {
    let Some(exe) = browser_or_skip("open_like_read") else {
        return;
    };
    let c = Call::new("open_like_read", exe).await;
    let site = Site::start().await;
    let out = c
        .run(json!({"action": "open", "url": site.url("form.html")}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text.contains("Contact form") && out.text.contains("「Save」"),
        "{}",
        out.text
    );
    c.run(json!({"action": "click", "text": "Save"})).await;
    let out = c.run(json!({"action": "wait", "text": "Thanks"})).await;
    assert!(!out.is_error && out.text.contains("Thanks"), "{}", out.text);
    let out = c
        .run(json!({"action": "wait", "text": "Never shown", "seconds": 1}))
        .await;
    assert!(
        out.is_error && out.text.contains("Never shown"),
        "{}",
        out.text
    );
    let out = c
        .run(json!({"action": "press", "text": "Name", "key": "ctrl+a"}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    c.run(json!({"action": "press", "key": "Backspace"})).await;
    let value = c
        .page()
        .await
        .evaluate("document.getElementById('name').value")
        .await
        .expect("read the field");
    assert_eq!(
        value, "",
        "ctrl+a selected the whole field, it typed no 'a'"
    );
    c.end().await;
}
