//! Pages the Bot's page opens join its tabs: the live view follows them and closing one goes back (#526).
//! Covers `pool/popups`.

use std::time::Duration;

use serde_json::json;

use super::common::{Call, Site, browser_or_skip, click};

async fn center(page: &anybot_browser::Page, id: &str) -> serde_json::Value {
    let js = format!(
        "(() => {{ const r = document.getElementById('{id}').getBoundingClientRect(); return {{x: r.x + r.width / 2, y: r.y + r.height / 2}}; }})()"
    );
    page.evaluate(&js).await.unwrap_or_default()
}

async fn titles(c: &Call) -> Vec<String> {
    let ctx = c.setup.ctx("tabs").0;
    c.browser()
        .tabs(&ctx)
        .await
        .into_iter()
        .map(|t| t.title)
        .collect()
}

async fn until_tabs(c: &Call, n: usize) -> Vec<String> {
    for _ in 0..60 {
        let now = titles(c).await;
        if now.len() == n {
            return now;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    titles(c).await
}

// FR-br-13
#[tokio::test]
async fn a_popup_joins_the_tabs_becomes_the_live_page_and_closing_it_goes_back() {
    let Some(exe) = browser_or_skip("popup_tabs") else {
        return;
    };
    let c = Call::new("popup_tabs", exe).await;
    let site = Site::start().await;
    let out = c
        .run(json!({"action": "open", "url": site.url("popup.html")}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    let opener = c.page().await;
    let browser = c.browser();
    let at = center(&opener, "pop").await;
    click(&opener, &at).await;
    let now = until_tabs(&c, 2).await;
    assert_eq!(now.len(), 2, "{now:?}");
    // the live view follows the popup, and the Bot's next step works in it
    let live = browser
        .live_page(c.setup.thread)
        .await
        .expect("a live page");
    assert_ne!(live.tab, opener.tab);
    let mut url = String::new();
    for _ in 0..60 {
        url = live.url_title().await.0;
        if url.ends_with("/next.html") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(url.ends_with("/next.html"), "{url}");
    let listed = c.run(json!({"action": "tabs"})).await;
    assert!(listed.text.contains("/next.html"), "{}", listed.text);
    // the popup closes itself (as a sign-in window does): back to the first page
    live.evaluate("window.close()").await.ok();
    let now = until_tabs(&c, 1).await;
    assert_eq!(now, vec!["Opener".to_owned()]);
    let back = browser
        .live_page(c.setup.thread)
        .await
        .expect("a live page");
    assert_eq!(back.tab, opener.tab);
    // a link that opens a new tab is the same
    let at = center(&back, "blank").await;
    click(&back, &at).await;
    let now = until_tabs(&c, 2).await;
    assert_eq!(now.len(), 2, "{now:?}");
    c.end().await;
}
