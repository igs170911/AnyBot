//! Posting with guards: what counts as a send, the log, the gate's submit rule and the sent action (wiki 83).

use anybot_store::{NewBrowserPost, PostFilter};
use serde_json::json;

use super::common::{Call, Recorder, Site, browser_or_skip, ok};

async fn start(name: &str, gate: std::sync::Arc<Recorder>) -> Option<(Call, Site)> {
    let exe = browser_or_skip(name)?;
    let c = Call::with_gate(name, exe, gate).await;
    let site = Site::start().await;
    let out = c
        .run(json!({"action": "open", "url": site.url("reply.html")}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    Some((c, site))
}

async fn write(c: &Call, text: &str) {
    let out = c
        .run(json!({"action": "type", "text": "Write a reply", "value": text}))
        .await;
    assert!(!out.is_error, "{}", out.text);
}

fn asked_submit(g: &Recorder) -> usize {
    g.asked()
        .iter()
        .filter(|a| a.contains("\"action\":\"submit\""))
        .count()
}

async fn profile_id(c: &Call) -> i64 {
    let list = ok(
        c.setup.db.bot_browser_profiles(c.setup.bot).await,
        "profiles",
    );
    list.first().map_or(0, |p| p.id)
}

// FR-br-16, FR-br-18
#[tokio::test]
async fn reply_is_a_send_and_asks_the_gate_but_postal_is_not() {
    let gate = Recorder::new("");
    let Some((c, _s)) = start("post_words", gate.clone()).await else {
        return;
    };
    write(&c, "Nice article, thanks for writing it").await;
    let out = c.run(json!({"action": "click", "text": "postal"})).await;
    assert!(out.text.contains("postal ok"), "{}", out.text);
    assert_eq!(asked_submit(&gate), 0, "postal is not a send");
    let out = c.run(json!({"action": "click", "text": "Reply"})).await;
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(asked_submit(&gate), 1, "{:?}", gate.asked());
    c.end().await;
}

// FR-br-16
#[tokio::test]
async fn enter_in_a_multi_line_box_is_a_send_but_in_a_one_line_field_it_is_not() {
    let gate = Recorder::new("");
    let Some((c, _s)) = start("post_enter", gate.clone()).await else {
        return;
    };
    let out = c
        .run(json!({"action": "type", "text": "Search here", "value": "tea", "submit": true}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(asked_submit(&gate), 0, "a search box is not a post");
    write(&c, "Some words to send").await;
    c.run(json!({"action": "press", "key": "Enter", "text": "Write a reply"}))
        .await;
    assert_eq!(asked_submit(&gate), 1, "{:?}", gate.asked());
    c.end().await;
}

// FR-br-18
#[tokio::test]
async fn a_refusal_of_the_submit_rule_keeps_the_words_in_the_box() {
    let gate = Recorder::new("\"action\":\"submit\"");
    let Some((c, _s)) = start("post_refused", gate.clone()).await else {
        return;
    };
    write(&c, "These words must not go out").await;
    let out = c.run(json!({"action": "click", "text": "Reply"})).await;
    assert!(
        out.is_error && out.text.contains("refused for the test"),
        "{}",
        out.text
    );
    let n = c
        .page()
        .await
        .evaluate("document.querySelectorAll('#comments div').length")
        .await;
    assert_eq!(ok(n, "count").as_i64(), Some(0));
    c.end().await;
}

// FR-br-17
#[tokio::test]
async fn the_same_article_is_not_answered_twice_by_one_profile() {
    let gate = Recorder::new("");
    let Some((c, s)) = start("post_twice", gate.clone()).await else {
        return;
    };
    write(&c, "First answer to this article").await;
    let first = c.run(json!({"action": "click", "text": "Reply"})).await;
    assert!(
        !first.is_error && first.text.contains("已送出"),
        "{}",
        first.text
    );
    write(&c, "A second answer to the same article").await;
    let second = c.run(json!({"action": "click", "text": "Reply"})).await;
    assert!(
        second.is_error && second.text.contains("回過這一篇"),
        "{}",
        second.text
    );
    assert_eq!(asked_submit(&gate), 1, "the repeat never reached the gate");
    // the answer is by profile id: another page of the same site is another article
    let other = c
        .run(json!({"action": "open", "url": s.url("reply.html?other=1")}))
        .await;
    assert!(!other.is_error, "{}", other.text);
    c.end().await;
}

// FR-br-17
#[tokio::test]
async fn an_older_reply_in_the_log_stops_a_new_one() {
    let Some((c, s)) = start("post_log", Recorder::new("")).await else {
        return;
    };
    let url = s.url("reply.html");
    let key = url.trim_start_matches("http://").to_owned();
    let row = NewBrowserPost {
        profile_id: profile_id(&c).await,
        bot_id: c.setup.bot,
        thread_id: 1,
        site: "127.0.0.1".into(),
        post_url: key,
        sent_url: String::new(),
        text: "earlier".into(),
    };
    ok(c.setup.db.record_browser_post(row, 60).await, "record");
    write(&c, "Words for an article answered already").await;
    let out = c.run(json!({"action": "click", "text": "Reply"})).await;
    assert!(out.is_error && out.text.contains("今天"), "{}", out.text);
    c.end().await;
}

// FR-br-17
#[tokio::test]
async fn sent_lists_what_this_profile_posted() {
    let Some((c, _s)) = start("post_sent", Recorder::new("")).await else {
        return;
    };
    let empty = c.run(json!({"action": "sent"})).await;
    assert!(empty.text.contains("沒有發文紀錄"), "{}", empty.text);
    write(&c, "An answer that goes into the log").await;
    c.run(json!({"action": "click", "text": "Reply"})).await;
    let out = c.run(json!({"action": "sent"})).await;
    assert!(
        out.text.contains("reply.html") && out.text.contains("comment-1"),
        "{}",
        out.text
    );
    let rows = ok(
        c.setup.db.browser_posts(PostFilter::default()).await,
        "rows",
    );
    assert_eq!(rows.len(), 1);
    c.end().await;
}
