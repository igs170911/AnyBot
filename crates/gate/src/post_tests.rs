//! Posting from the browser: one card per post, and 「always allow」 for a site means no more cards there.

use std::time::Duration;

use anybot_store::{Hook, NewGateRule};
use anybot_tools::Gate;
use anybot_tools::test_support::{Setup, setup};
use serde_json::{Value, json};
use tokio::sync::watch;

use crate::{Choice, GateCall, PermissionGate, Verdict};

fn call(s: &Setup, id: &str, args: Value) -> (GateCall, watch::Sender<bool>) {
    let (tx, stop) = watch::channel(false);
    let c = GateCall {
        bot_id: s.bot,
        thread_id: s.thread,
        turn_id: 1,
        step: 1,
        call_id: id.into(),
        tool: "browser".into(),
        category: Some("browser".into()),
        args,
        stop,
    };
    (c, tx)
}

async fn cards(s: &Setup) -> Vec<Value> {
    let events = s.db.read_since(0, 1000).await.unwrap();
    let asked = events.into_iter().filter(|e| e.data.kind == "gate.asked");
    asked
        .map(|e| serde_json::from_str(&e.data.body).unwrap())
        .collect()
}

fn send_at(site: &str, word: &str) -> Value {
    json!({"action": "submit", "url": format!("https://{site}/compose"), "text": word})
}

// INV-br-4, FR-br-18
#[tokio::test]
async fn a_site_is_asked_about_once_whatever_its_send_button_says() {
    for word in ["送出", "Send", "發佈", "Post"] {
        let s = setup("gate-post-once", 1).await;
        let g =
            PermissionGate::new(s.db.clone(), "/h/u".into()).with_timeout(Duration::from_secs(5));
        // the click itself is left to the tool, which knows whether it is a post
        let (c, _a) = call(&s, "click", json!({"action": "click", "text": word}));
        assert!(matches!(g.check(&c).await, Verdict::Allow(_)));
        assert!(cards(&s).await.is_empty(), "{word}");
        let (c, _b) = call(&s, "first", send_at("x.test", word));
        let always = async {
            for _ in 0..300 {
                if let Some(card) = cards(&s).await.pop() {
                    assert_eq!(card["allow_always"], true, "{word}: {card}");
                    let d = &card["drafts"][0];
                    let t = |k: &str| d[k].as_str().unwrap().to_owned();
                    let edits = [(t("category"), t("action"), t("target"), t("machine"))];
                    if g.answer(s.thread, 1, "first", Choice::AllowAlways, &edits) == Ok(true) {
                        return;
                    }
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            panic!("no card for {word}");
        };
        let (got, ()) = tokio::join!(g.check(&c), always);
        assert!(matches!(got, Verdict::Allow(_)), "{word}");
        let (c, _c) = call(&s, "second", send_at("x.test", word));
        assert!(matches!(g.check(&c).await, Verdict::Allow(_)), "{word}");
        assert_eq!(cards(&s).await.len(), 1, "{word}");
        // another site is still asked about
        let g = g.with_timeout(Duration::from_millis(50));
        let (c, _d) = call(&s, "other", send_at("y.test", word));
        assert!(matches!(g.check(&c).await, Verdict::Deny(_)), "{word}");
    }
}

// INV-br-4
#[tokio::test]
async fn a_send_button_that_is_no_post_still_asks_and_a_blocked_one_stays_blocked() {
    let s = setup("gate-post-not", 1).await;
    let g =
        PermissionGate::new(s.db.clone(), "/h/u".into()).with_timeout(Duration::from_millis(50));
    // asked again by the tool with the address (even one that is empty): judged like any click
    for url in ["https://shop.test/pay", ""] {
        let args = json!({"action": "click", "url": url, "text": "送出"});
        let (c, _a) = call(&s, &format!("click{url}"), args);
        assert!(matches!(g.check(&c).await, Verdict::Deny(_)), "{url}");
    }
    let asked = cards(&s).await.len();
    assert_eq!(asked, 2);
    for (action, target, result) in [
        ("submit", "x.test", "allow"),
        ("click", "* text:送出", "block"),
    ] {
        let rule = NewGateRule {
            category: "browser".into(),
            action: action.into(),
            target: target.into(),
            machine: "*".into(),
            result: result.into(),
            note: String::new(),
            enabled: true,
            hook: Hook::default(),
        };
        s.db.gate_add_rule(s.bot, rule).await.unwrap();
    }
    let (c, _b) = call(&s, "blocked", send_at("x.test", "送出"));
    assert!(matches!(g.check(&c).await, Verdict::Deny(_)));
    let (c, _c) = call(&s, "fine", send_at("x.test", "發佈"));
    assert!(matches!(g.check(&c).await, Verdict::Allow(_)));
    assert_eq!(cards(&s).await.len(), asked, "neither of these asked");
}
