//! What a tab says about itself (#532): an ordinary windowed Chromium on its own screen, with
//! nothing disguised: no "HeadlessChrome", the browser's own brands, `navigator.webdriver` as it is.

use serde_json::json;

use super::common::{Call, Site, browser_or_skip};

#[tokio::test]
async fn a_tab_does_not_say_headless() {
    let Some(exe) = browser_or_skip("identity") else {
        return;
    };
    let c = Call::new("identity", exe).await;
    let site = Site::start().await;
    let out = c
        .run(json!({"action": "open", "url": site.url("index.html")}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    let page = c.page().await;
    let ua = page.evaluate("navigator.userAgent").await;
    let ua = ua
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    assert!(ua.contains("Chrome/") && !ua.contains("Headless"), "{ua}");
    let hints = page
        .evaluate(
            "JSON.stringify(navigator.userAgentData.brands) + navigator.userAgentData.platform",
        )
        .await;
    let hints = hints
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    // the windowed browser is not dressed up as Google Chrome: it says what it is
    assert!(
        hints.contains("Chromium") && !hints.contains("Headless"),
        "{hints}"
    );
    // a window on a screen of its own, the same size as an ordinary desktop
    let screen = page.evaluate("screen.width + 'x' + screen.height").await;
    assert_eq!(
        screen
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .as_deref(),
        Some("1920x1080")
    );
    assert_eq!(c.browser().display(), anybot_browser::Display::Own);
    c.end().await;
}
