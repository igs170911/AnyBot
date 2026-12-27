//! open, read, screenshot, tabs, back and wait through the `browser` tool (FR-br-5, FR-br-8, NFR-br-6).

use std::time::Duration;

use anybot_tools::test_support::setup;
use serde_json::json;

use super::common::{Call, Site, browser_or_skip};

async fn start(name: &str) -> Option<(Call, Site)> {
    let exe = browser_or_skip(name)?;
    Some((Call::new(name, exe).await, Site::start().await))
}

// FR-br-5
#[tokio::test]
async fn open_then_read_gives_text_and_numbered_elements_and_hides_secrets() {
    let Some((c, site)) = start("open_then_read").await else {
        return;
    };
    let out = c
        .run(json!({"action": "open", "url": site.url("password.html")}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("Login page"), "{}", out.text);
    let read = c
        .run(json!({"action": "read", "mode": "elements"}))
        .await
        .text;
    assert!(read.contains("[1] input text「user」"), "{read}");
    assert!(read.contains("alice"), "{read}");
    assert!(read.contains("[2] input password"), "{read}");
    assert!(read.contains("[3] input text「card」"), "{read}");
    assert!(read.matches("（已填）").count() == 2, "{read}");
    assert!(
        !read.contains("s3cret-pw") && !read.contains("4111111111111111"),
        "{read}"
    );
    c.end().await;
}

// INV-br-2: a one-time code is as secret as a password, however the page names its field
#[tokio::test]
async fn codes_and_card_numbers_are_hidden_and_other_fields_are_not() {
    let Some((c, site)) = start("hidden_codes").await else {
        return;
    };
    c.run(json!({"action": "open", "url": site.url("codes.html")}))
        .await;
    let read = c
        .run(json!({"action": "read", "mode": "elements"}))
        .await
        .text;
    assert!(!read.contains("s3cret"), "{read}");
    for n in 1..=5 {
        assert!(read.contains(&format!("open-{n}")), "{read}");
    }
    assert_eq!(read.matches("（已填）").count(), 9 + 4, "{read}");
    c.end().await;
}

// NFR-br-6
#[tokio::test]
async fn reading_the_same_page_again_keeps_every_number() {
    let Some((c, site)) = start("reading_again").await else {
        return;
    };
    c.run(json!({"action": "open", "url": site.url("form.html")}))
        .await;
    let first = c.run(json!({"action": "read"})).await.text;
    assert!(first.contains("「Save」") && first.contains("「付款」"));
    for _ in 0..10 {
        assert_eq!(c.run(json!({"action": "read"})).await.text, first);
    }
    c.end().await;
}

// FR-br-5
#[tokio::test]
async fn text_is_cut_at_twenty_thousand_characters_and_elements_at_two_hundred_fifty() {
    let Some((c, site)) = start("read_limits").await else {
        return;
    };
    c.run(json!({"action": "open", "url": site.url("long.html")}))
        .await;
    let long = c.run(json!({"action": "read"})).await.text;
    assert!(long.contains("from="), "it says where the text goes on");
    let body: String = long.split("可以操作的元素").next().unwrap_or("").to_owned();
    assert!(body.chars().count() < 20_400, "{}", body.chars().count());
    assert!(body.contains("Paragraph 1:") && !body.contains("Paragraph 500:"));
    c.run(json!({"action": "open", "url": site.url("many.html")}))
        .await;
    let many = c
        .run(json!({"action": "read", "mode": "elements"}))
        .await
        .text;
    assert_eq!(many.matches("→").count(), 250);
    assert!(many.contains("還有 50 個元素"), "{many}");
    c.end().await;
}

#[tokio::test]
async fn table_and_find_modes_show_their_own_part() {
    let Some((c, site)) = start("table_find").await else {
        return;
    };
    c.run(json!({"action": "open", "url": site.url("form.html")}))
        .await;
    let table = c.run(json!({"action": "read", "mode": "table"})).await.text;
    assert!(
        table.contains("Item | Price") && table.contains("Cake | 5"),
        "{table}"
    );
    let find = c
        .run(json!({"action": "read", "mode": "find", "query": "thanks"}))
        .await
        .text;
    assert!(find.contains("找不到"), "{find}");
    let find = c
        .run(json!({"action": "read", "mode": "find", "query": "save"}))
        .await
        .text;
    assert!(
        find.contains("「Save」") && !find.contains("「Hover me」"),
        "{find}"
    );
    c.end().await;
}

// FR-br-8
#[tokio::test]
async fn a_screenshot_is_a_png_file_scaled_to_1280_wide_and_cut_at_4000_high() {
    let Some((c, site)) = start("screenshot").await else {
        return;
    };
    c.run(json!({"action": "open", "url": site.url("wide.html")}))
        .await;
    let wide = c.run(json!({"action": "screenshot"})).await;
    assert!(!wide.is_error, "{}", wide.text);
    let (w, _) = c.shot_size(&wide);
    assert_eq!(w, 1280, "{}", wide.text);
    c.run(json!({"action": "open", "url": site.url("long.html")}))
        .await;
    let tall = c.run(json!({"action": "screenshot", "boxes": false})).await;
    let (w, h) = c.shot_size(&tall);
    assert!(w <= 1280 && h == 4000, "{w}x{h}");
    // the numbered boxes are gone from the page afterwards
    let left = c
        .page()
        .await
        .evaluate("document.getElementById('__anybot_boxes') === null")
        .await;
    assert_eq!(left.unwrap(), json!(true));
    c.end().await;
}

#[tokio::test]
async fn tabs_back_and_wait() {
    let Some((c, site)) = start("tabs_back_wait").await else {
        return;
    };
    assert!(
        c.run(json!({"action": "tabs"}))
            .await
            .text
            .contains("還沒有開")
    );
    c.run(json!({"action": "open", "url": site.url("index.html")}))
        .await;
    c.run(json!({"action": "open", "url": site.url("next.html")}))
        .await;
    let back = c.run(json!({"action": "back"})).await;
    assert!(back.text.contains("index.html"), "{}", back.text);
    c.run(json!({"action": "open", "url": site.url("form.html"), "new_tab": true}))
        .await;
    let tabs = c.run(json!({"action": "tabs"})).await.text;
    assert!(
        tabs.contains("[1] ") && tabs.contains("[2]（目前）") && tabs.contains("Form page"),
        "{tabs}"
    );
    let first = c
        .run(json!({"action": "read", "tab": 1, "mode": "elements"}))
        .await;
    assert!(first.text.contains("Index page"), "{}", first.text);
    let t = std::time::Instant::now();
    let waited = c.run(json!({"action": "wait", "seconds": 0.5})).await;
    assert!(!waited.is_error && t.elapsed() >= Duration::from_millis(500));
    assert!(c.run(json!({"action": "read", "tab": 9})).await.is_error);
    assert!(c.run(json!({"action": "fly"})).await.is_error);
    c.end().await;
}

#[tokio::test]
async fn without_a_browser_the_tool_says_so_and_suggests_web_fetch() {
    let s = setup("see-nobrowser", 0).await;
    let browser = anybot_browser::Browser::new(
        s.db.clone(),
        std::sync::Arc::new(anybot_tools::test_support::AllowAll),
    )
    .with_executable("/nonexistent/chromium".into());
    let check: std::sync::Arc<dyn anybot_tools::PermitCheck> =
        std::sync::Arc::new(anybot_tools::test_support::AcceptAll);
    let tool = browser.tools(&check).remove(0);
    let (ctx, _stop) = s.ctx("c1");
    let out = tool
        .run(json!({"action": "open", "url": "http://127.0.0.1:1/"}), ctx)
        .await;
    assert!(
        out.is_error && out.text.contains("web_fetch"),
        "{}",
        out.text
    );
}
