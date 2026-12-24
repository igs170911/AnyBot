//! Steps that cannot be done: each says why in words the model can act on, and the page stays as it was (FR-br-5 to FR-br-12).

use serde_json::{Value, json};

use super::common::{Call, Site, browser_or_skip, ok};

async fn start(name: &str, page: &str) -> Option<(Call, Site)> {
    let exe = browser_or_skip(name)?;
    let c = Call::new(name, exe).await;
    let site = Site::start().await;
    let out = c
        .run(json!({"action": "open", "url": site.url(page)}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    Some((c, site))
}

/// Every one of `steps` is refused with its words.
async fn all_refused(c: &Call, steps: &[(Value, &str)]) {
    for (step, why) in steps {
        let out = c.run(step.clone()).await;
        assert!(out.is_error, "{step}: {}", out.text);
        assert!(out.text.contains(why), "{step}: {}", out.text);
    }
}

// FR-br-5, FR-br-7
#[tokio::test]
async fn a_step_that_cannot_be_done_says_why_and_changes_nothing() {
    let Some((c, _site)) = start("refused_steps", "form.html").await else {
        return;
    };
    let work = c.work_folder("refused").await;
    ok(std::fs::write(work.join("a.txt"), "a"), "write the file");
    let before = c.run(json!({"action": "read"})).await.text;
    let steps = [
        (json!({"action": "dance"}), "dance"),
        (json!({"action": "click"}), "id"),
        (json!({"action": "click", "text": "Nowhere"}), "Nowhere"),
        (
            json!({"action": "select", "text": "Name", "value": "x"}),
            "不是下拉選單",
        ),
        (
            json!({"action": "select", "text": "Color", "value": "green"}),
            "Red",
        ),
        (json!({"action": "dialog"}), "沒有對話框"),
        (json!({"action": "type", "secret": 1}), "沒有秘密庫"),
        (json!({"action": "eval"}), "js"),
        (json!({"action": "eval", "js": "nothing.here"}), "nothing"),
        (
            json!({"action": "upload", "path": "none.txt", "text": "Name"}),
            "找不到檔案",
        ),
        (
            json!({"action": "upload", "path": "a.txt", "text": "Name"}),
            "不是選檔案的欄位",
        ),
        (json!({"action": "download"}), "沒有開始下載"),
        (
            json!({"action": "download", "url": "ftp://example.com/a"}),
            "網址要是",
        ),
        (
            json!({"action": "open", "url": "ftp://example.com/a"}),
            "網址要是",
        ),
    ];
    all_refused(&c, &steps).await;
    let after = c.run(json!({"action": "read"})).await.text;
    assert_eq!(before, after);
    c.end().await;
}

// FR-br-6
#[tokio::test]
async fn a_question_of_the_page_is_answered_in_words_and_nothing_else_goes_on_meanwhile() {
    let Some((c, _site)) = start("refused_prompt", "odd.html").await else {
        return;
    };
    all_refused(
        &c,
        &[(json!({"action": "click", "text": "Closed for now"}), "停用")],
    )
    .await;
    let out = c.run(json!({"action": "click", "text": "Tell me"})).await;
    assert!(out.text.contains("Your name?"), "{}", out.text);
    all_refused(
        &c,
        &[
            (json!({"action": "click", "text": "Wait"}), "dialog"),
            (json!({"action": "eval", "js": "1"}), "dialog"),
        ],
    )
    .await;
    let out = c.run(json!({"action": "dialog", "prompt": "Ann"})).await;
    assert!(out.text.contains("Hello Ann"), "{}", out.text);
    c.end().await;
}

// FR-br-4
#[tokio::test]
async fn going_back_stops_at_the_first_page() {
    let Some((c, site)) = start("refused_back", "index.html").await else {
        return;
    };
    c.run(json!({"action": "open", "url": site.url("next.html")}))
        .await;
    let out = c.run(json!({"action": "back"})).await;
    assert!(!out.is_error, "{}", out.text);
    let mut last = out;
    for _ in 0..3 {
        if last.is_error {
            break;
        }
        last = c.run(json!({"action": "back"})).await;
    }
    assert!(last.text.contains("沒有上一頁"), "{}", last.text);
    c.end().await;
}

// FR-br-10, FR-br-12
#[tokio::test]
async fn an_address_nobody_may_open_is_not_opened_and_a_file_is_put_inside_the_folder() {
    let Some(exe) = browser_or_skip("refused_open") else {
        return;
    };
    let c = Call::new("refused_open", exe).await;
    let site = Site::start().await;
    let out = c
        .run(json!({"action": "open", "url": "http://169.254.169.254/latest"}))
        .await;
    assert!(out.is_error && out.text.contains("169.254"), "{}", out.text);
    c.run(json!({"action": "open", "url": site.url("index.html")}))
        .await;
    let work = c.work_folder("refused-download").await;
    let out = c
        .run(json!({"action": "download", "url": site.url("file.txt"), "path": "../kept.txt"}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    assert!(work.join("kept.txt").is_file(), "inside the folder");
    c.end().await;
}
