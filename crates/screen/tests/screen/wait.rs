//! `wait` (#585): looks until a text shows up or goes away, and answers like an action.

use serde_json::json;

use crate::support::open_world;

// FR-scr-5
#[tokio::test]
async fn wait_returns_when_the_text_shows_or_goes_and_says_so_when_it_gives_up() {
    let w = open_world("screen-wait").await;
    w.shot().await;
    let fake = w.fake.clone();
    let later = tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        fake.show("files");
    });
    let out = w
        .call(json!({"action": "wait", "text": "report.txt", "timeout": 5}))
        .await;
    later.await.unwrap();
    assert!(
        !out.is_error
            && out.text.contains("等到「report.txt」出現了")
            && out.text.contains("] report.txt"),
        "{}",
        out.text
    );
    assert!(out.detail.is_none());
    let gone = w
        .call(json!({"action": "wait", "gone": "Display", "timeout": 1}))
        .await;
    assert!(
        !gone.is_error && gone.text.contains("消失了"),
        "{}",
        gone.text
    );
    let never = w
        .call(json!({"action": "wait", "text": "nothing like this", "timeout": 1}))
        .await;
    assert!(
        never.is_error && never.text.contains("等了 1 秒"),
        "{}",
        never.text
    );
    let bad = w.call(json!({"action": "wait"})).await;
    assert!(bad.is_error && bad.text.contains("gone"), "{}", bad.text);
    // not a step of a batch
    let batch = w
        .call(json!({"action": "batch", "steps": [{"action": "wait", "text": "x"}, {"action": "key", "key": "Enter"}]}))
        .await;
    assert!(batch.is_error, "{}", batch.text);
}
