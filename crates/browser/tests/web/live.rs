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
