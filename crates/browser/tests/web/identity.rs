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
    // On macOS the off-screen window shares the host display (launch::own_screen).
    let size = page
        .evaluate("[screen.width, screen.height]")
        .await
        .unwrap();
    if cfg!(target_os = "macos") {
        assert!(size[0].as_u64().unwrap() > 0 && size[1].as_u64().unwrap() > 0);
    } else {
        assert_eq!(size, serde_json::json!([1920, 1080]));
    }
    assert_eq!(c.browser().display(), anybot_browser::Display::Own);
    c.end().await;
}

// open with another profile named goes to a tab of that profile: going on in
// the current tab would open the page logged in as the other account
#[tokio::test]
async fn open_with_another_profile_named_uses_a_tab_of_that_profile() {
    let Some(exe) = browser_or_skip("open_profile") else {
        return;
    };
    let c = Call::new("open-profile", exe).await;
    let site = Site::start().await;
    let first = c
        .run(json!({"action": "open", "url": site.url("index.html")}))
        .await;
    assert!(!first.is_error, "{}", first.text);
    // given after the Bot's own profile exists, so it is not taken as the default
    let db = &c.setup.db;
    let shop = db.create_browser_profile("shop").await.unwrap();
    db.set_browser_profile_bots(shop.id, vec![c.setup.bot])
        .await
        .unwrap();
    // the Bot is told which one it is in and what it may change to
    let again = c
        .run(json!({"action": "open", "url": site.url("index.html")}))
        .await;
    assert!(again.text.contains("可用：shop"), "{}", again.text);
    assert!(!first.text.contains("可用："), "{}", first.text);
    let own = c.page().await.state().profile_id();
    assert_ne!(own, shop.id);
    let second = c
        .run(json!({"action": "open", "url": site.url("index.html"), "profile": "shop"}))
        .await;
    assert!(!second.is_error, "{}", second.text);
    assert_eq!(c.page().await.state().profile_id(), shop.id);
    c.end().await;
}
