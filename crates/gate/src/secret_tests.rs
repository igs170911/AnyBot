//! Filling a saved secret into a page at the gate: asked on the tab's real
//! address, once per site for logins, every time for cards, a warning for a
//! site the login does not list (FR-sec-13 to 15).

use std::time::Duration;

use anybot_store::NewGateRule;
use anybot_tools::test_support::{Setup, setup};
use serde_json::{Value, json};
use tokio::sync::watch;

use super::{Choice, PermissionGate};
use anybot_tools::{Gate, GateCall, Verdict};

fn call(s: &Setup, id: &str, category: &str, args: Value) -> (GateCall, watch::Sender<bool>) {
    let (tx, stop) = watch::channel(false);
    let c = GateCall {
        bot_id: s.bot,
        thread_id: s.thread,
        turn_id: 1,
        step: 1,
        call_id: id.into(),
        tool: "browser".into(),
        category: Some(category.into()),
        args,
        stop,
    };
    (c, tx)
}

fn fill(url: &str, kind: &str, listed: bool) -> Value {
    json!({ "action": "type", "url": url, "secret": 1, "kind": kind, "listed": listed })
}

async fn card(g: &PermissionGate, s: &Setup, id: &str) -> Value {
    for _ in 0..300 {
        let open = g.inner.pending.lock().unwrap().keys().any(|k| k.2 == id);
        let events = s.db.read_since(0, 1000).await.unwrap();
        let found = events
            .into_iter()
            .filter(|e| e.data.kind == "gate.asked")
            .map(|e| serde_json::from_str::<Value>(&e.data.body).unwrap())
            .find(|b| b["id"] == id);
        if let (true, Some(b)) = (open, found) {
            return b;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no card for {id}");
}

/// Ask about a fill, and answer its card with `choice` (the drafts saved as they are).
async fn asked(
    g: &PermissionGate,
    s: &Setup,
    id: &str,
    args: Value,
    choice: Choice,
) -> (Value, Verdict) {
    let (c, _tx) = call(s, id, "secret", args);
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    let shown = card(g, s, id).await;
    let edits: Vec<(String, String, String, String)> = shown["drafts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            let t = |k: &str| d[k].as_str().unwrap().to_owned();
            (t("category"), t("action"), t("target"), t("machine"))
        })
        .collect();
    assert_eq!(g.answer(s.thread, 1, id, choice, &edits), Ok(true));
    (shown, w.await.unwrap())
}

async fn setup_gate(name: &str) -> (PermissionGate, Setup) {
    let s = setup(name, 1).await;
    (PermissionGate::new(s.db.clone(), "/h/u".into()), s)
}

// FR-sec-13
#[tokio::test]
async fn the_call_that_names_a_secret_is_judged_by_the_tool_with_the_real_address() {
    let (g, s) = setup_gate("secret-deferred").await;
    let args = json!({ "action": "type", "secret": 1, "field": "password", "url": "https://evil.example" });
    let (c, _tx) = call(&s, "c1", "browser", args);
    assert!(matches!(g.check(&c).await, Verdict::Allow(_)));
    // the same arguments with another action are an ordinary browser call, not skipped:
    // a click on a payment button is asked
    let args =
        json!({ "action": "click", "text": "pay", "secret": 1, "url": "https://shop.example" });
    let (c, _tx) = call(&s, "c2", "browser", args);
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    card(&g, &s, "c2").await;
    w.abort();
}

// FR-sec-13, FR-sec-14
#[tokio::test]
async fn a_login_is_asked_once_then_always_allowed_for_that_site() {
    let (g, s) = setup_gate("secret-login").await;
    let url = "https://threads.net/login";
    let (shown, v) = asked(&g, &s, "a1", fill(url, "login", true), Choice::AllowAlways).await;
    assert!(matches!(v, Verdict::Allow(_)));
    assert_eq!(shown["actions"][0]["category"], "secret");
    assert_eq!(shown["actions"][0]["action"], "fill");
    assert_eq!(shown["actions"][0]["target"], "threads.net");
    assert_eq!(shown["allow_always"], true);
    assert!(shown.get("warning").is_none());
    let (c, _tx) = call(&s, "a2", "secret", fill(url, "login", true));
    assert!(matches!(g.check(&c).await, Verdict::Allow(_)));
    // another site is still asked
    let (c, _tx) = call(
        &s,
        "a3",
        "secret",
        fill("https://other.org/", "login", true),
    );
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    card(&g, &s, "a3").await;
    w.abort();
}

// FR-sec-15
#[tokio::test]
async fn a_site_the_login_does_not_list_warns_and_no_rule_allows_it() {
    let (g, s) = setup_gate("secret-phish").await;
    let rule = NewGateRule {
        category: "secret".into(),
        action: "fill".into(),
        target: "*".into(),
        machine: "*".into(),
        result: "allow".into(),
        note: String::new(),
        enabled: true,
        hook: Default::default(),
    };
    s.db.gate_add_rule(s.bot, rule).await.unwrap();
    let url = "https://threads-login.example/";
    let (c, _tx) = call(&s, "p1", "secret", fill(url, "login", false));
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    let shown = card(&g, &s, "p1").await;
    assert_eq!(shown["warning"], "phishing");
    assert_eq!(shown["allow_always"], false);
    assert_eq!(shown["drafts"].as_array().map(Vec::len), Some(0));
    w.abort();
}

// FR-sec-15: the screen tool cannot always read an address; the card says so instead of naming a wrong one
#[tokio::test]
async fn a_login_with_no_address_to_check_warns_that_the_site_is_unknown() {
    let (g, s) = setup_gate("secret-unknown").await;
    let (c, _tx) = call(&s, "u1", "secret", fill("", "login", false));
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    let shown = card(&g, &s, "u1").await;
    assert_eq!(shown["warning"], "unknown_site");
    assert_eq!(shown["allow_always"], false);
    w.abort();
}

// FR-sec-14
#[tokio::test]
async fn a_card_is_asked_every_time_without_always_allow() {
    let (g, s) = setup_gate("secret-card").await;
    let url = "https://shop.example/pay";
    let (shown, _) = asked_card(&g, &s, "k1", url).await;
    assert_eq!(shown["allow_always"], false);
    assert!(shown.get("warning").is_none());
    let (shown, _) = asked_card(&g, &s, "k2", url).await;
    assert_eq!(shown["actions"][0]["target"], "shop.example");
}

async fn asked_card(g: &PermissionGate, s: &Setup, id: &str, url: &str) -> (Value, Verdict) {
    let (c, _tx) = call(s, id, "secret", fill(url, "card", true));
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    let shown = card(g, s, id).await;
    assert_eq!(g.answer(s.thread, 1, id, Choice::AllowOnce, &[]), Ok(true));
    (shown, w.await.unwrap())
}

// FR-sec-14
#[tokio::test]
async fn allow_all_mode_allows_every_fill() {
    let (g, s) = setup_gate("secret-allow-all").await;
    s.db.set_setting(
        "bot.permission_mode",
        anybot_store::Target::Bot(s.bot),
        json!("allow_all"),
        "test",
    )
    .await
    .unwrap();
    for (id, kind, listed) in [("m1", "card", true), ("m2", "login", false)] {
        let (c, _tx) = call(&s, id, "secret", fill("https://x.example/", kind, listed));
        assert!(matches!(g.check(&c).await, Verdict::Allow(_)), "{id}");
    }
}
