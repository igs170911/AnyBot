//! The machine's own Firefox and Safari against a real public page (run by hand or by
//! `make check-all`). Built on a Mac only, where both are (Firefox to be installed; Safari
//! always): a machine without the browser fails and says so, it never passes by skipping.

use std::sync::Arc;

use anybot_store::Target;
use anybot_tools::Questions;
use anybot_tools::test_support::{AllowAll, setup};
use serde_json::json;

use super::Kind;
use crate::act::dispatch;
use crate::pool::Browser;

fn nothing() -> Option<std::path::PathBuf> {
    None
}

async fn reads_example(kind: Kind) {
    assert!(
        kind.program().is_some(),
        "no {} on this machine: install it to run this test",
        kind.name()
    );
    let s = setup(&format!("real-sys-{}", kind.name()), 0).await;
    let questions = Questions::default();
    let browser = Browser::new(s.db.clone(), Arc::new(AllowAll))
        .with_finder(nothing)
        .with_questions(questions.clone())
        .with_system_kind(kind == Kind::Safari);
    s.db.set_setting("browser.source", Target::System, json!("system"), "browser")
        .await
        .unwrap();
    let (ctx, _stop) = s.ctx("real-1");
    // a card (Safari asking to be allowed) is answered "not now", so the test ends instead of waiting
    let thread = s.thread;
    let asked = tokio::spawn(async move {
        let skip = crate::provide::coded("browser_get_skip", &json!({}));
        for _ in 0..2400 {
            if questions.answer(thread, skip.clone()) {
                return true;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        false
    });
    let open = json!({ "action": "open", "url": "https://example.com/" });
    let opened = dispatch(&browser, &open, &ctx).await;
    let read = dispatch(&browser, &json!({ "action": "read" }), &ctx).await;
    browser.shutdown_all().await;
    assert!(
        !(asked.is_finished() && asked.await.unwrap_or(false)),
        "{} asked the person for something first (Safari: turn on Develop > Allow Remote Automation)",
        kind.name()
    );
    let opened = opened.unwrap();
    assert!(!opened.is_error, "{}", opened.text);
    let read = read.unwrap();
    assert!(read.text.contains("Example Domain"), "{}", read.text);
}

#[tokio::test]
#[ignore = "starts the machine's own Firefox and opens a real page"]
async fn real_firefox_reads_example_com() {
    reads_example(Kind::Firefox).await;
}

#[tokio::test]
#[ignore = "starts the machine's own Safari and opens a real page; needs Allow Remote Automation"]
async fn real_safari_reads_example_com() {
    reads_example(Kind::Safari).await;
}
