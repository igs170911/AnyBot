//! Real websites (#532), run by hand only: the Bot's windowed browser reaches Shopee's sign-in
//! page (not its crawler captcha) and Google's sign-in popup opens. Nothing is typed and no one
//! signs in. `cargo test -p anybot-browser --test web real_sites -- --ignored --nocapture`;
//! the pictures land in `target/real-sites/`.

use std::path::Path;
use std::time::Duration;

use base64::Engine;
use serde_json::json;

use super::common::{Call, ok};

async fn save(page: &anybot_browser::Page, name: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/real-sites");
    ok(std::fs::create_dir_all(&dir), "make the folder");
    let shot = ok(
        page.cmd("Page.captureScreenshot", json!({ "format": "png" }))
            .await,
        "take the picture",
    );
    let png = ok(
        base64::engine::general_purpose::STANDARD.decode(shot["data"].as_str().unwrap_or_default()),
        "decode the picture",
    );
    ok(std::fs::write(dir.join(name), png), "save the picture");
}

#[tokio::test]
#[ignore = "reaches real websites; run by hand"]
async fn shopee_shows_its_sign_in_page_and_google_opens_its_popup() {
    // the browser the Bots use, not Playwright's
    let Some(exe) = anybot_browser::find_browser() else {
        eprintln!("skipping real_sites: no browser on this machine");
        return;
    };
    let c = Call::new("real-sites", exe).await;
    let out = c
        .run(json!({"action": "open", "url": "https://shopee.tw/buyer/login"}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    tokio::time::sleep(Duration::from_secs(5)).await;
    let page = c.page().await;
    let (url, title) = page.url_title().await;
    println!("shopee: {url} | {title}");
    save(&page, "shopee.png").await;
    assert!(
        url.contains("/buyer/login") && !url.contains("captcha"),
        "{url}"
    );
    let ua = page
        .evaluate("navigator.userAgent + ' webdriver=' + navigator.webdriver")
        .await;
    println!("{ua:?}");
    // the first visit asks for a language
    let lang = c.run(json!({"action": "click", "text": "繁體中文"})).await;
    println!("language: {}", lang.text);
    tokio::time::sleep(Duration::from_secs(2)).await;
    let click = c.run(json!({"action": "click", "text": "Google"})).await;
    println!("click Google: {}", click.text);
    tokio::time::sleep(Duration::from_secs(6)).await;
    let tabs = c.run(json!({"action": "tabs"})).await;
    println!("tabs: {}", tabs.text);
    assert!(tabs.text.contains("accounts.google.com"), "{}", tabs.text);
    let popup = c.page().await;
    save(&popup, "google-popup.png").await;
    c.end().await;
}
