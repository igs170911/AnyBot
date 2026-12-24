//! The live view sends pictures while someone watches and nothing otherwise (FR-br-13, NFR-br-2).

use std::time::Duration;

use serde_json::json;

use super::common::{Call, Site, browser_or_skip, click};

// FR-br-13, NFR-br-2
#[tokio::test]
async fn a_watcher_gets_frames_of_the_tab_and_none_after_it_leaves() {
    let Some(exe) = browser_or_skip("live_frames") else {
        return;
    };
    let c = Call::new("live_frames", exe).await;
    let site = Site::start().await;
    let out = c
        .run(json!({"action": "open", "url": site.url("index.html")}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    let page = c.page().await;
    let browser = c.browser();
    assert!(browser.live_page(c.setup.thread).await.is_some());
    assert!(browser.live_page(c.setup.thread + 99).await.is_none());
    // a step handed to the person on this page is watched through its words (#670)
    let seen = anybot_tools::BrowserPage::text(browser, c.setup.thread).await;
    assert!(seen.is_some_and(|t| t.contains("Welcome")));
    assert!(
        anybot_tools::BrowserPage::text(browser, c.setup.thread + 99)
            .await
            .is_none()
    );
    let mut cast = browser.watch(&page).await.expect("start the screencast");
    let frame = cast.next(Duration::from_secs(2)).await;
    let frame = frame.expect("a frame arrives");
    assert!(frame.data.len() > 100 && frame.width > 0 && frame.height > 0);
    drop(cast);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(browser.watchers(&page), 0);
    c.end().await;
}

async fn center(page: &anybot_browser::Page, id: &str) -> serde_json::Value {
    let js = format!(
        "(() => {{ const r = document.getElementById('{id}').getBoundingClientRect(); return {{x: r.x + r.width / 2, y: r.y + r.height / 2}}; }})()"
    );
    page.evaluate(&js).await.unwrap_or_default()
}

// FR-br-14
#[tokio::test]
async fn the_person_can_click_and_type_in_the_bots_tab() {
    let Some(exe) = browser_or_skip("take_over_input") else {
        return;
    };
    let c = Call::new("take_over_input", exe).await;
    let site = Site::start().await;
    let out = c
        .run(json!({"action": "open", "url": site.url("reply.html")}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    let page = c.page().await;
    let at = center(&page, "b-postal").await;
    click(&page, &at).await;
    let said = page
        .evaluate("document.getElementById('out').textContent")
        .await
        .expect("read");
    assert_eq!(said, "postal ok");
    let at = center(&page, "box").await;
    click(&page, &at).await;
    let words = json!({"type": "text", "text": "typed by a person"});
    anybot_browser::send_input(&page, &words)
        .await
        .expect("text");
    let value = page
        .evaluate("document.getElementById('box').value")
        .await
        .expect("read");
    assert_eq!(value, "typed by a person");
    assert!(
        anybot_browser::send_input(&page, &json!({"type": "nope"}))
            .await
            .is_err()
    );
    c.end().await;
}

// FR-br-14
#[tokio::test]
async fn the_person_can_drag_press_a_shortcut_and_use_the_right_button_in_the_bots_tab() {
    let Some(exe) = browser_or_skip("take_over_full_input") else {
        return;
    };
    let c = Call::new("take_over_full_input", exe).await;
    let site = Site::start().await;
    let out = c
        .run(json!({"action": "open", "url": site.url("reply.html")}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    let page = c.page().await;
    let send = |v: serde_json::Value| {
        let page = page.clone();
        async move { anybot_browser::send_input(&page, &v).await.expect("input") }
    };
    let at = center(&page, "box").await;
    click(&page, &at).await;
    send(json!({"type": "text", "text": "hello world"})).await;
    // a drag from the left edge of the box to the right selects what it crosses
    let x = at["x"].as_f64().unwrap_or(0.0);
    let rect = page
        .evaluate("(() => { const r = document.getElementById('box').getBoundingClientRect(); return [r.x, r.y]; })()")
        .await
        .unwrap_or_default();
    let box_x = rect[0].as_f64().unwrap_or(0.0);
    // the first line of the box, where the text is
    let y = rect[1].as_f64().unwrap_or(0.0) + 10.0;
    let left = json!({"x": box_x + 4.0, "y": y, "button": "left", "count": 1});
    let mut down = left.clone();
    down["type"] = json!("down");
    send(down).await;
    for step in 1..=4 {
        let at_x = box_x + 4.0 + (x - box_x - 4.0) * f64::from(step) / 4.0;
        send(json!({"type": "move", "x": at_x, "y": y, "buttons": 1})).await;
    }
    send(json!({"type": "up", "x": x, "y": y, "button": "left", "count": 1})).await;
    let selected = page
        .evaluate("(() => { const b = document.getElementById('box'); return b.selectionEnd - b.selectionStart; })()")
        .await
        .unwrap_or_default();
    assert!(
        selected.as_i64().unwrap_or(0) > 0,
        "the drag selected {selected}"
    );
    // ctrl+a then a letter replaces everything
    send(json!({"type": "key", "key": "a", "mods": ["ctrl"]})).await;
    send(json!({"type": "key", "key": "x", "mods": []})).await;
    let value = page
        .evaluate("document.getElementById('box').value")
        .await
        .unwrap_or_default();
    assert_eq!(value, "x");
    send(json!({"type": "key", "key": "Backspace", "mods": []})).await;
    let value = page
        .evaluate("document.getElementById('box').value")
        .await
        .unwrap_or_default();
    assert_eq!(value, "");
    // the right button reaches the page as a context menu
    page.evaluate("window.menus = 0; document.addEventListener('contextmenu', (e) => { window.menus++; e.preventDefault(); })")
        .await
        .expect("listen");
    for kind in ["down", "up"] {
        send(json!({"type": kind, "x": x, "y": y, "button": "right", "count": 1})).await;
    }
    let menus = page.evaluate("window.menus").await.unwrap_or_default();
    assert_eq!(menus, 1);
    c.end().await;
}

// FR-br-13
#[tokio::test]
async fn a_viewer_follows_the_tab_the_bot_works_in_until_there_is_none() {
    let Some(exe) = browser_or_skip("live_follow") else {
        return;
    };
    let c = Call::new("live_follow", exe).await;
    let site = Site::start().await;
    let first = site.url("index.html");
    let out = c.run(json!({"action": "open", "url": first})).await;
    assert!(!out.is_error, "{}", out.text);
    // a step handed to the person brings the tab to the front; a conversation without one is left alone
    for thread in [c.setup.thread, c.setup.thread + 99] {
        anybot_tools::BrowserPage::in_view(c.browser(), thread, true).await;
    }
    let (tx, mut rx) = tokio::sync::mpsc::channel(4);
    let (browser, thread) = (c.browser().clone(), c.setup.thread);
    let following = tokio::spawn(async move { browser.follow(thread, tx).await });
    // what `want` says yes to comes within a few seconds
    let mut until = async |want: &dyn Fn(&str, &serde_json::Value) -> bool| {
        let found = tokio::time::timeout(Duration::from_secs(10), async {
            while let Some((name, body)) = rx.recv().await {
                if want(name, &body) {
                    return true;
                }
            }
            false
        });
        found.await.unwrap_or(false)
    };
    let shows = |tail: &'static str| {
        move |name: &str, b: &serde_json::Value| {
            name == "state" && b["url"].as_str().is_some_and(|u| u.ends_with(tail))
        }
    };
    assert!(until(&shows("/index.html")).await);
    assert!(until(&|name, b| name == "frame" && b["w"].as_u64() > Some(0)).await);
    // the Bot goes on in another tab: the viewer sees that one
    let next = json!({"action": "open", "url": site.url("next.html"), "new_tab": true});
    c.run(next).await;
    assert!(until(&shows("/next.html")).await);
    c.end().await;
    assert!(until(&|_, b| b["live"] == false).await);
    drop(rx);
    let ended = tokio::time::timeout(Duration::from_secs(5), following).await;
    assert!(ended.is_ok(), "following ends with the viewer");
}

// FR-br-13, NFR-br-2: a page that does not change is still shown once
#[tokio::test]
async fn a_still_page_gives_its_first_picture_to_everyone_who_comes() {
    let Some(exe) = browser_or_skip("live_still") else {
        return;
    };
    let c = Call::new("live_still", exe).await;
    let site = Site::start().await;
    c.run(json!({"action": "open", "url": site.url("next.html")}))
        .await;
    let page = c.page().await;
    let mut first = c.browser().watch(&page).await.expect("start");
    assert!(first.next(Duration::from_secs(2)).await.is_some());
    // the second joins the running screencast, which has nothing new to say
    let mut second = c.browser().watch(&page).await.expect("join");
    assert_eq!(c.browser().watchers(&page), 2);
    let got = second.next(Duration::from_millis(500)).await;
    assert!(got.is_some_and(|f| f.width > 0 && f.height > 0));
    assert_eq!(second.page().tab, page.tab);
    assert!(format!("{second:?}").contains("Screencast"));
    c.end().await;
}
