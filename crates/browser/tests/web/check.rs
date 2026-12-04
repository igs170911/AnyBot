//! The check before publishing: a refusal keeps the words back, a check that cannot run asks the person (FR-br-19).

use std::sync::Arc;

use anybot_tools::{BoxFuture, PostCheck, Questions};
use serde_json::json;

use super::common::{Call, Site, browser_or_skip};

/// A check that gives the same answer every time and counts its calls.
struct Fixed(
    Result<Option<String>, String>,
    std::sync::atomic::AtomicUsize,
);

impl PostCheck for Fixed {
    fn check<'a>(
        &'a self,
        _ctx: &'a anybot_tools::ToolContext,
        _text: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, String>> {
        self.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let r = self.0.clone();
        Box::pin(async move { r })
    }
}

fn fixed(r: Result<Option<String>, String>) -> Arc<Fixed> {
    Arc::new(Fixed(r, std::sync::atomic::AtomicUsize::new(0)))
}

async fn start(name: &str, check: Arc<Fixed>, q: Questions) -> Option<(Call, Site)> {
    let exe = browser_or_skip(name)?;
    let c = Call::with_check(name, exe, check, q).await;
    let site = Site::start().await;
    let out = c
        .run(json!({"action": "open", "url": site.url("reply.html")}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    let out = c
        .run(json!({"action": "type", "text": "Write a reply", "value": "Some words to send out"}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    Some((c, site))
}

async fn comments(c: &Call) -> i64 {
    let n = c
        .page()
        .await
        .evaluate("document.querySelectorAll('#comments div').length")
        .await;
    n.ok().and_then(|v| v.as_i64()).unwrap_or(-1)
}

// FR-br-19
#[tokio::test]
async fn words_the_check_refuses_are_not_sent_and_the_reason_comes_back() {
    let check = fixed(Ok(Some("too rude".to_owned())));
    let Some((c, _s)) = start("check_refuse", check.clone(), Questions::default()).await else {
        return;
    };
    let out = c.run(json!({"action": "click", "text": "Reply"})).await;
    assert!(
        out.is_error && out.text.contains("too rude"),
        "{}",
        out.text
    );
    assert_eq!(comments(&c).await, 0);
    c.end().await;
}

// FR-br-19
#[tokio::test]
async fn a_check_that_cannot_run_asks_and_sends_only_when_the_person_says_so() {
    for (answer, sent) in [(true, 1), (false, 0)] {
        let q = Questions::default();
        let name = format!("check_ask_{answer}");
        let Some((c, _s)) = start(&name, fixed(Err("no model".into())), q.clone()).await else {
            return;
        };
        let thread = c.setup.thread;
        let reply = tokio::spawn({
            let q = q.clone();
            async move {
                for _ in 0..200 {
                    let text = if answer {
                        "@i18n:{\"code\":\"post_check_send\"}"
                    } else {
                        "@i18n:{\"code\":\"post_check_stop\"}"
                    };
                    if q.answer(thread, text.to_owned()) {
                        return;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                }
            }
        });
        let out = c.run(json!({"action": "click", "text": "Reply"})).await;
        let _ = reply.await;
        assert_eq!(out.is_error, !answer, "{}", out.text);
        assert_eq!(comments(&c).await, sent, "{}", out.text);
        c.end().await;
    }
}

// FR-br-19
#[tokio::test]
async fn a_check_that_passes_lets_the_words_go() {
    let check = fixed(Ok(None));
    let Some((c, _s)) = start("check_pass", check.clone(), Questions::default()).await else {
        return;
    };
    let out = c.run(json!({"action": "click", "text": "Reply"})).await;
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(comments(&c).await, 1);
    assert_eq!(check.1.load(std::sync::atomic::Ordering::Relaxed), 1);
    c.end().await;
}
