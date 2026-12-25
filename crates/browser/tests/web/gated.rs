//! The gate in front of the browser's steps: links, labels, eval, upload and download (FR-br-10 to FR-br-12, NFR-br-5).

use serde_json::json;

use super::common::{Call, Recorder, Site, browser_or_skip, click, ok};

async fn start(name: &str, gate: std::sync::Arc<Recorder>, page: &str) -> Option<(Call, Site)> {
    let exe = browser_or_skip(name)?;
    let c = Call::with_gate(name, exe, gate).await;
    let site = Site::start().await;
    let out = c
        .run(json!({"action": "open", "url": site.url(page)}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    Some((c, site))
}

// FR-br-11, NFR-br-5
#[tokio::test]
async fn a_link_that_redirects_to_the_metadata_address_is_blocked() {
    let Some((c, _s)) = start("meta_link", Recorder::new(""), "index.html").await else {
        return;
    };
    let out = c
        .run(json!({"action": "click", "text": "Cloud metadata"}))
        .await;
    assert!(out.text.contains("169.254.169.254"), "{}", out.text);
    let (url, _) = c.page().await.url_title().await;
    assert!(!url.contains("169.254"), "{url}");
    c.end().await;
}

// FR-br-10
#[tokio::test]
async fn every_new_address_is_asked_about_and_a_refusal_keeps_the_page() {
    let gate = Recorder::new("next.html");
    let Some((c, _s)) = start("nav_gate", gate.clone(), "index.html").await else {
        return;
    };
    let out = c.run(json!({"action": "click", "text": "Next page"})).await;
    assert!(out.text.contains("refused for the test"), "{}", out.text);
    let (url, _) = c.page().await.url_title().await;
    assert!(url.ends_with("index.html") || url.ends_with('/'), "{url}");
    assert!(gate.asked().iter().any(|a| a.contains("next.html")));
    c.end().await;
}

// FR-br-12
#[tokio::test]
async fn a_click_by_number_hands_the_button_text_to_the_gate() {
    let gate = Recorder::new("付款");
    let Some((c, _s)) = start("label_gate", gate.clone(), "form.html").await else {
        return;
    };
    let read = c
        .run(json!({"action": "read", "mode": "elements"}))
        .await
        .text;
    let pay = read
        .lines()
        .find(|l| l.contains("「付款」"))
        .and_then(|l| l.trim_start().strip_prefix('['))
        .and_then(|l| l.split(']').next())
        .and_then(|n| n.parse::<u64>().ok())
        .unwrap_or(0);
    let out = c.run(json!({"action": "click", "id": pay})).await;
    assert!(out.is_error && out.text.contains("refused"), "{}", out.text);
    let text = c
        .page()
        .await
        .evaluate("document.getElementById('out').textContent")
        .await;
    assert_eq!(ok(text, "page text").as_str(), Some("Nothing yet"));
    assert!(
        gate.asked()
            .iter()
            .any(|a| a.contains("\"action\":\"click\"") && a.contains("付款")),
        "{:?}",
        gate.asked()
    );
    c.end().await;
}

// FR-br-10
#[tokio::test]
async fn eval_reads_but_a_script_that_writes_is_refused() {
    let Some((c, _s)) = start("eval_ro", Recorder::new(""), "form.html").await else {
        return;
    };
    let out = c
        .run(json!({"action": "eval", "js": "document.title"}))
        .await;
    assert!(
        !out.is_error && out.text.contains("Form page"),
        "{}",
        out.text
    );
    let out = c
        .run(json!({"action": "eval", "js": "document.getElementById('out').textContent = 'hacked'"}))
        .await;
    assert!(out.is_error, "{}", out.text);
    let text = c
        .page()
        .await
        .evaluate("document.getElementById('out').textContent")
        .await;
    assert_eq!(ok(text, "page text").as_str(), Some("Nothing yet"));
    c.end().await;
}

// FR-br-9
#[tokio::test]
async fn upload_goes_through_the_file_read_gate_and_download_lands_in_the_work_folder() {
    let gate = Recorder::new("");
    let Some((c, _s)) = start("transfer", gate.clone(), "form.html").await else {
        return;
    };
    let work = c.work_folder("transfer").await;
    let note = work.join("note.txt");
    ok(std::fs::write(&note, "hello"), "write the file to send");
    c.run(json!({"action": "read", "mode": "elements"})).await;
    let out = c
        .run(json!({"action": "upload", "text": "up", "path": "note.txt"}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    let n = c
        .page()
        .await
        .evaluate("document.getElementById('up').files.length")
        .await;
    assert_eq!(ok(n, "files").as_u64(), Some(1));
    assert!(
        gate.asked()
            .iter()
            .any(|a| a.starts_with("read_file:") && a.contains("note.txt"))
    );
    let seen = "window.seen = []; for (const k of ['mousemove', 'mousedown', 'mouseup']) addEventListener(k, () => seen.push(k), true)";
    ok(c.page().await.evaluate(seen).await, "watch the mouse");
    let out = c
        .run(json!({"action": "download", "text": "Download file", "path": "got.txt"}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    assert!(work.join("got.txt").is_file(), "{}", out.text);
    // a press with no move before it is lost on a busy computer
    let mouse = c.page().await.evaluate("seen.join()").await;
    assert_eq!(
        ok(mouse, "mouse").as_str(),
        Some("mousemove,mousedown,mouseup")
    );
    c.end().await;
}

// FR-br-14
#[tokio::test]
async fn a_link_the_person_clicks_while_driving_is_not_asked_about_but_the_bots_is() {
    let gate = Recorder::new("next.html");
    let Some((c, _s)) = start("person_nav", gate.clone(), "index.html").await else {
        return;
    };
    let page = c.page().await;
    let at = page
        .evaluate(
            "(() => { const r = [...document.links].find(a => a.textContent === 'Next page').getBoundingClientRect(); return {x: r.x + r.width / 2, y: r.y + r.height / 2}; })()",
        )
        .await
        .unwrap_or_default();
    let before = gate.asked().len();
    click(&page, &at).await;
    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
    let (url, _) = page.url_title().await;
    assert!(
        url.ends_with("/next.html"),
        "the person's click went through: {url}"
    );
    assert_eq!(
        gate.asked().len(),
        before,
        "no card for the person's own click"
    );
    c.end().await;
}
