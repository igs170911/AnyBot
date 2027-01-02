//! Words typed to find something (the page's find bar, the address bar, a search box) are no words to post: a click on
//! "reply" after them writes nothing down, wherever the page shows them (12-31: the Bot looked for its own name, and
//! the name on the page was taken for its reply; the real one would have been refused).

use proptest::prelude::*;
use serde_json::{Value, json};

use super::post::{Rig, URL, WORDS, rig_on};

/// A thread with a search box and a reply box, the page of one of its comments, and the thread with something new.
fn scene() -> String {
    let bar = |url: &str| json!({"key": "bar", "role": "entry", "name": "Address and search bar", "rect": [100, 40, 500, 30], "value": url});
    let find = |value: &str| json!({"key": "find", "role": "entry", "name": "搜尋", "rect": [620, 40, 120, 30], "value": value});
    let page = |more: Vec<Value>| json!({"program": "Google-chrome", "title": "Threads", "elements": more});
    let the_box = json!({"key": "box", "role": "text field", "name": "Write a reply", "rect": [100, 100, 500, 80]});
    let its_box = json!({"key": "its", "role": "text field", "name": "Write a reply", "rect": [100, 100, 500, 80]});
    let reply = json!({"key": "quiet", "role": "button", "name": "回覆", "rect": [220, 200, 100, 40], "goto": "comment"});
    let post = json!({"key": "send", "role": "button", "name": "發佈", "rect": [100, 200, 100, 40], "goto": "new"});
    let shown =
        json!({"key": "shown", "role": "label", "name": WORDS, "rect": [100, 300, 500, 40]});
    json!({"width": 800, "height": 600, "start": "thread", "screens": {
        "thread": page(vec![bar(URL), find(""), the_box, reply, post]),
        "comment": page(vec![bar("https://www.threads.net/@b/post/Y2"), its_box]),
        "new": page(vec![bar(URL), shown]),
        "searching": page(vec![bar(URL), find(WORDS)]),
    }})
    .to_string()
}

async fn rig(name: &str) -> Rig {
    rig_on(name, "thread", &scene()).await
}

/// Ways to look for `text`, each as the calls the Bot makes.
fn searched(way: usize, text: &str) -> Vec<Value> {
    let typed = |t: &str| json!({"action": "type", "text": t});
    let key = |k: &str| json!({"action": "key", "key": k});
    match way {
        0 => vec![key("ctrl+f"), typed(text), key("Escape")],
        1 => vec![key("ctrl+f"), typed(&format!("{text}\n")), key("Escape")],
        2 => vec![key("ctrl+l"), typed(text), key("Escape")],
        3 => vec![json!({"action": "type", "name": "搜尋", "text": text})],
        _ => vec![json!({"action": "type", "name": "Address and search bar", "text": text})],
    }
}

async fn looks_for(r: &Rig, way: usize, text: &str) {
    r.call(json!({"action": "screenshot"})).await;
    for call in searched(way, text) {
        let out = r.call(call).await;
        assert!(!out.is_error, "{}", out.text);
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]

    // INV-post-7
    #[test]
    fn words_typed_to_find_something_are_never_written_down_as_a_post(
        way in 0usize..5, name in "[a-z]{3,8}\\.[0-9]{3,7}|[a-z]{4,20}|[\u{4e00}-\u{4fff}]{2,12}",
    ) {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let r = rig("post-searched").await;
            looks_for(&r, way, &name).await;
            // the reply button of somebody's comment opens a page of its own
            let out = r.call(json!({"action": "click", "name": "回覆"})).await;
            assert!(!out.text.contains("送出"), "way {way}: {}", out.text);
            r.fake.rename("shown", &format!("{name} 的大頭貼照"));
            r.fake.show("new");
            let out = r.call(json!({"action": "screenshot"})).await;
            assert!(!out.text.contains("已確認送出"), "way {way}: {}", out.text);
            assert!(r.posts().await.is_empty(), "way {way}");
        });
    }
}

// INV-post-7, INV-post-6: looking for the own name does not make the Bot forget what it sent
#[tokio::test]
async fn a_reply_is_still_written_down_after_looking_for_the_own_name() {
    let r = rig("post-searched-later").await;
    let out = r.reply(json!({"action": "click", "name": "回覆"})).await;
    assert!(out.text.contains("還沒確認送出"), "{}", out.text);
    looks_for(&r, 0, "sunny.2553832").await;
    r.fake.show("new");
    let out = r.call(json!({"action": "screenshot"})).await;
    assert!(out.text.contains("已確認送出"), "{}", out.text);
    assert_eq!(r.posts().await[0].text, WORDS);
}

// INV-post-7: the words in a search box are not the post either
#[tokio::test]
async fn words_shown_only_in_a_search_box_are_no_sign_of_a_post() {
    let r = rig("post-searched-box").await;
    r.reply(json!({"action": "click", "name": "回覆"})).await;
    r.fake.show("searching");
    let out = r.call(json!({"action": "screenshot"})).await;
    assert!(!out.text.contains("已確認送出"), "{}", out.text);
    assert!(r.posts().await.is_empty());
}

// INV-post-7: once the find bar is closed, the words typed are the reply's again (its box tells no text)
#[tokio::test]
async fn a_reply_typed_after_the_find_bar_was_closed_is_written_down() {
    let r = rig("post-searched-then").await;
    r.fake.set_deaf(true);
    for call in [
        json!({"action": "screenshot"}),
        json!({"action": "click", "name": "Write a reply"}),
        json!({"action": "key", "key": "ctrl+f"}),
        json!({"action": "type", "text": "sunny"}),
        json!({"action": "key", "key": "Escape"}),
        json!({"action": "type", "text": WORDS}),
        // the box cannot be read: the Bot has to look at it first
        json!({"action": "click", "name": "發佈"}),
        json!({"action": "screenshot"}),
        json!({"action": "click", "name": "發佈"}),
    ] {
        r.call(call).await;
    }
    let posts = r.posts().await;
    assert_eq!(posts.len(), 1);
    assert_eq!(posts[0].text, WORDS);
}
