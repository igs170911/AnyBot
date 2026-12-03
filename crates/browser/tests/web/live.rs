//! The live view sends pictures while someone watches and nothing otherwise (FR-br-13, NFR-br-2).

use std::time::Duration;

use serde_json::json;

use super::common::{Call, Site, browser_or_skip};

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
    let click = json!({"type": "click", "x": at["x"], "y": at["y"]});
    anybot_browser::send_input(&page, &click)
        .await
        .expect("click");
    let said = page
        .evaluate("document.getElementById('out').textContent")
        .await
        .expect("read");
    assert_eq!(said, "postal ok");
    let at = center(&page, "box").await;
    let focus = json!({"type": "click", "x": at["x"], "y": at["y"]});
    anybot_browser::send_input(&page, &focus)
        .await
        .expect("focus");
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
