//! Filling saved logins and cards into a page: the fixed field finder, the gate on the
//! tab's real address, no eval afterwards, black blocks in screenshots (FR-sec-12 to FR-sec-17).

use std::sync::{Arc, Mutex, OnceLock};

use anybot_browser::Page;
use anybot_store::{FileSource, Kind, NewSecret, Vault};
use anybot_tools::{BoxFuture, Gate, GateCall, Permit, Verdict};
use serde_json::{Value, json};

use super::common::{Call, Site, browser_or_skip, ok};

const PASSWORD: &str = "Hunter2-pass";
const TOTP: &str = "GEZDGNBVGY3TQOJQ";

/// Records what it is asked; may move the tab while a fill waits, as a slow user would.
#[derive(Default)]
struct Spy {
    seen: Mutex<Vec<GateCall>>,
    page: OnceLock<Page>,
    move_to: Mutex<Option<String>>,
}

impl Gate for Spy {
    fn check<'a>(&'a self, call: &'a GateCall) -> BoxFuture<'a, Verdict> {
        if let Ok(mut s) = self.seen.lock() {
            s.push(call.clone());
        }
        let away = (call.category.as_deref() == Some("secret"))
            .then(|| self.move_to.lock().ok().and_then(|m| m.clone()))
            .flatten();
        let page = self.page.get().cloned();
        Box::pin(async move {
            if let (Some(to), Some(page)) = (away, page) {
                let _ = page.evaluate(&format!("location.href = '{to}'")).await;
                tokio::time::sleep(std::time::Duration::from_millis(800)).await;
            }
            Verdict::Allow(Permit::unchecked())
        })
    }
}

impl Spy {
    fn fills(&self) -> Vec<Value> {
        self.seen
            .lock()
            .map(|s| {
                s.iter()
                    .filter(|c| c.category.as_deref() == Some("secret"))
                    .map(|c| c.args.clone())
                    .collect()
            })
            .unwrap_or_default()
    }
}

fn vault_of(c: &Call) -> Vault {
    let dir = ok(
        c.setup.db.path().parent().ok_or("no folder"),
        "the database folder",
    );
    Vault::new(Arc::new(FileSource::new(dir)))
}

async fn add(c: &Call, kind: Kind, name: &str, fields: &Value) -> i64 {
    let new = NewSecret {
        kind,
        name: name.into(),
        env_name: None,
        hint: String::new(),
        bots: Vec::new(),
        value: fields.to_string(),
    };
    ok(
        vault_of(c).add_secret(&c.setup.db, new).await,
        "add a secret",
    )
}

async fn login(c: &Call, sites: &[&str]) -> i64 {
    let fields =
        json!({"sites": sites, "username": "me@example.org", "password": PASSWORD, "totp": TOTP});
    add(c, Kind::Login, "demo", &fields).await
}

async fn start(name: &str) -> Option<(Call, Site, Arc<Spy>)> {
    let exe = browser_or_skip(name)?;
    let spy = Arc::new(Spy::default());
    let c = Call::with_vault(name, exe, spy.clone(), true).await;
    let site = Site::start().await;
    let out = c
        .run(json!({"action": "open", "url": site.url("login.html")}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    let _ = spy.page.set(c.page().await);
    Some((c, site, spy))
}

async fn value_of(c: &Call, id: &str) -> String {
    let v = ok(
        c.page()
            .await
            .evaluate(&format!("document.getElementById('{id}').value"))
            .await,
        "read a field",
    );
    v.as_str().unwrap_or_default().to_owned()
}

// FR-sec-13, FR-sec-17
#[tokio::test]
async fn a_login_is_filled_by_the_fixed_finder_and_the_value_never_comes_back() {
    let Some((c, _site, spy)) = start("fill_login").await else {
        return;
    };
    let id = login(&c, &["127.0.0.1"]).await;
    let mut said = String::new();
    for field in ["username", "password", "otp"] {
        let out = c
            .run(json!({"action": "type", "secret": id, "field": field}))
            .await;
        assert!(!out.is_error, "{}", out.text);
        said.push_str(&out.text);
    }
    assert_eq!(value_of(&c, "u").await, "me@example.org");
    assert_eq!(value_of(&c, "p").await, PASSWORD);
    let code = value_of(&c, "o").await;
    assert!(
        code.len() == 6 && code.chars().all(|d| d.is_ascii_digit()),
        "{code}"
    );
    for secret in [PASSWORD, "me@example.org", &code] {
        assert!(!said.contains(secret), "{said}");
    }
    // nothing the Bot, the steps or the log could hold has the value
    let events = ok(c.setup.db.read_since(0, 5000).await, "events");
    assert!(events.iter().all(|e| !e.data.body.contains(PASSWORD)));
    let asked = spy.fills();
    assert_eq!(asked.len(), 3);
    assert!(
        asked[0]["url"]
            .as_str()
            .is_some_and(|u| u.contains("127.0.0.1"))
    );
    assert_eq!(asked[0]["listed"], true);
    c.end().await;
}

// FR-sec-15
#[tokio::test]
async fn a_site_the_login_does_not_list_is_flagged_to_the_gate() {
    let Some((c, _site, spy)) = start("fill_unlisted").await else {
        return;
    };
    let id = login(&c, &["threads.net"]).await;
    let out = c
        .run(json!({"action": "type", "secret": id, "field": "password", "url": "https://threads.net"}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    let asked = spy.fills();
    // the address is the tab's own, not the one the model wrote
    assert!(
        asked[0]["url"]
            .as_str()
            .is_some_and(|u| u.contains("127.0.0.1"))
    );
    assert_eq!(asked[0]["listed"], false);
    c.end().await;
}

// FR-sec-15
#[tokio::test]
async fn a_tab_that_moves_while_the_gate_waits_gets_nothing() {
    let Some((c, _site, spy)) = start("fill_moved").await else {
        return;
    };
    let id = login(&c, &["127.0.0.1"]).await;
    // another host name for this machine: the address changes, the page is still ours
    if let Ok(mut m) = spy.move_to.lock() {
        *m = Some(_site.url("next.html").replace("127.0.0.1", "localhost"));
    }
    let out = c
        .run(json!({"action": "type", "secret": id, "field": "password"}))
        .await;
    assert!(out.is_error, "{}", out.text);
    assert!(out.text.contains("取消"), "{}", out.text);
    assert!(!out.text.contains(PASSWORD));
    c.end().await;
}

// FR-sec-16
#[tokio::test]
async fn a_card_goes_in_on_this_machine_and_is_asked_as_a_card() {
    let Some((c, _site, spy)) = start("fill_card").await else {
        return;
    };
    let card =
        json!({"number": "4242 4242 4242 4242", "expiry": "12/29", "cvv": "987", "holder": "A B"});
    let id = add(&c, Kind::Card, "visa", &card).await;
    let out = c
        .run(json!({"action": "type", "secret": id, "field": "number"}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(value_of(&c, "c").await, "4242424242424242");
    assert_eq!(spy.fills()[0]["kind"], "card");
    let out = c
        .run(json!({"action": "type", "secret": id, "field": "password"}))
        .await;
    assert!(out.is_error, "{}", out.text);
    c.end().await;
}

// FR-sec-17
#[tokio::test]
async fn a_tab_that_was_filled_takes_no_eval() {
    let Some((c, _site, _spy)) = start("fill_eval").await else {
        return;
    };
    let id = login(&c, &["127.0.0.1"]).await;
    let out = c.run(json!({"action": "eval", "js": "1 + 1"})).await;
    assert!(!out.is_error, "{}", out.text);
    c.run(json!({"action": "type", "secret": id, "field": "username"}))
        .await;
    let out = c.run(json!({"action": "eval", "js": "1 + 1"})).await;
    assert!(out.is_error && out.text.contains("eval"), "{}", out.text);
    c.end().await;
}

// FR-sec-12
#[tokio::test]
async fn a_screenshot_covers_the_password_and_card_fields_and_takes_the_blocks_away() {
    let Some((c, _site, _spy)) = start("fill_shot").await else {
        return;
    };
    let out = c.run(json!({"action": "screenshot"})).await;
    assert!(!out.is_error, "{}", out.text);
    let page = c.page().await;
    let seen = ok(page.evaluate("window.__seen").await, "read the log");
    // password, one-time code, card number and security code
    assert!(
        seen.as_array().is_some_and(|a| a.iter().any(|n| n == 4)),
        "{seen}"
    );
    let left = ok(
        page.evaluate("!!document.getElementById('__anybot_mask')")
            .await,
        "look for the blocks",
    );
    assert_eq!(left, false);
    c.end().await;
}
