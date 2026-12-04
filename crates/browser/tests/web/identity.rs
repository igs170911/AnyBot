//! What a tab says about itself: no "HeadlessChrome" in the user agent or the client hints.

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
    assert!(
        hints.contains("Google Chrome") && !hints.contains("Headless"),
        "{hints}"
    );
    c.end().await;
}
