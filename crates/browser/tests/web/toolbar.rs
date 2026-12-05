//! The toolbar of the live view: back, forward, reload, a typed address and the tabs list (#526).
//! Covers `pool/toolbar`.

use std::time::Duration;

use serde_json::{Value, json};

use super::common::{Call, Recorder, Site, browser_or_skip, ok};

async fn url_of(c: &Call) -> String {
    for _ in 0..50 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let (url, _) = c.page().await.url_title().await;
        if !url.is_empty() {
            return url;
        }
    }
    String::new()
}

async fn until_url(c: &Call, tail: &str) -> String {
    let mut url = String::new();
    for _ in 0..60 {
        url = c.page().await.url_title().await.0;
        if url.ends_with(tail) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    url
}

// FR-br-14
#[tokio::test]
async fn the_person_goes_back_forward_reloads_and_types_an_address() {
    let Some(exe) = browser_or_skip("toolbar_nav") else {
        return;
    };
    let gate = Recorder::new("");
    let c = Call::with_gate("toolbar_nav", exe, gate.clone()).await;
    let site = Site::start().await;
    let thread = c.setup.thread;
    for page in ["index.html", "next.html"] {
        let out = c
            .run(json!({"action": "open", "url": site.url(page)}))
            .await;
        assert!(!out.is_error, "{}", out.text);
    }
    let b = c.browser();
    let go = |op: &str| json!({"type": "nav", "op": op});
    ok(b.input(thread, &go("back")).await, "back");
    assert!(until_url(&c, "/index.html").await.ends_with("/index.html"));
    ok(b.input(thread, &go("forward")).await, "forward");
    assert!(until_url(&c, "/next.html").await.ends_with("/next.html"));
    ok(b.input(thread, &go("reload")).await, "reload");
    // an address the person typed is asked of the gate like the Bot's own open, even while they drive
    let asked = gate.asked().len();
    let typed = json!({"type": "nav", "op": "go", "url": site.url("long.html")});
    ok(b.input(thread, &typed).await, "go");
    assert!(until_url(&c, "/long.html").await.ends_with("/long.html"));
    assert!(gate.asked().len() > asked, "{:?}", gate.asked());
    assert!(
        b.input(
            thread,
            &json!({"type": "nav", "op": "go", "url": "not a url"})
        )
        .await
        .is_err()
    );
    assert!(url_of(&c).await.ends_with("/long.html"));
    c.end().await;
}

// FR-br-14
#[tokio::test]
async fn a_typed_address_the_gate_refuses_is_not_opened() {
    let Some(exe) = browser_or_skip("toolbar_refused") else {
        return;
    };
    let c = Call::with_gate("toolbar_refused", exe, Recorder::new("nope.example")).await;
    let site = Site::start().await;
    let out = c
        .run(json!({"action": "open", "url": site.url("index.html")}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    let (b, thread) = (c.browser(), c.setup.thread);
    let typed = json!({"type": "nav", "op": "go", "url": "https://nope.example/"});
    assert!(b.input(thread, &typed).await.is_err());
    assert!(c.page().await.url_title().await.0.ends_with("/index.html"));
    // #532: the live view says why, as a code the page translates, with the gate's own reason
    let why = refused_now(&c).await;
    assert!(why.starts_with("@i18n:"), "{why}");
    assert!(
        why.contains("browser_url_denied") && why.contains("refused for the test"),
        "{why}"
    );
    let meta = json!({"type": "nav", "op": "go", "url": "http://169.254.169.254/"});
    assert!(b.input(thread, &meta).await.is_err());
    assert!(refused_now(&c).await.contains("browser_url_metadata"));
    let bad = json!({"type": "nav", "op": "go", "url": "not a url"});
    assert!(b.input(thread, &bad).await.is_err());
    assert!(refused_now(&c).await.contains("browser_url_bad"));
    // steering again takes the reason away
    ok(
        b.input(thread, &json!({"type": "nav", "op": "reload"}))
            .await,
        "reload",
    );
    assert_eq!(refused_now(&c).await, "");
    c.end().await;
}

/// The reason the live view shows now for the last typed address, `""` for none.
async fn refused_now(c: &Call) -> String {
    let (tx, mut rx) = tokio::sync::mpsc::channel(8);
    let b = c.browser().clone();
    let thread = c.setup.thread;
    let follow = tokio::spawn(async move { b.follow(thread, tx).await });
    let mut why = String::new();
    while let Some((name, body)) = rx.recv().await {
        if name == "state" {
            why = body["refused"].as_str().unwrap_or_default().to_owned();
            break;
        }
    }
    follow.abort();
    why
}

fn ids(tabs: &Value) -> Vec<String> {
    tabs.as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t["id"].as_str().map(str::to_owned))
        .collect()
}

// FR-br-13
#[tokio::test]
async fn the_tabs_list_shows_every_tab_and_the_person_can_switch_and_close() {
    let Some(exe) = browser_or_skip("toolbar_tabs") else {
        return;
    };
    let c = Call::new("toolbar_tabs", exe).await;
    let site = Site::start().await;
    for page in ["index.html", "next.html"] {
        let out = c
            .run(json!({"action": "open", "url": site.url(page), "new_tab": true}))
            .await;
        assert!(!out.is_error, "{}", out.text);
    }
    let (b, thread) = (c.browser(), c.setup.thread);
    let tabs = b.thread_tabs(thread).await;
    let all = ids(&tabs);
    assert_eq!(all.len(), 2, "{tabs}");
    assert_eq!(tabs[1]["current"], true);
    assert_eq!(tabs[0]["current"], false);
    ok(
        b.input(
            thread,
            &json!({"type": "tab", "op": "switch", "id": all[0]}),
        )
        .await,
        "switch",
    );
    assert_eq!(b.thread_tabs(thread).await[0]["current"], true);
    ok(
        b.input(thread, &json!({"type": "tab", "op": "close", "id": all[0]}))
            .await,
        "close",
    );
    assert_eq!(ids(&b.thread_tabs(thread).await), vec![all[1].clone()]);
    assert!(
        b.input(thread, &json!({"type": "tab", "op": "close", "id": "gone"}))
            .await
            .is_err()
    );
    c.end().await;
}
