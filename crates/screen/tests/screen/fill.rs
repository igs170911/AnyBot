//! Typing a saved login on the screen: the address the browser shows decides whether the gate is told the site is
//! listed, the value is typed but never shown, and a `{{secret:…}}` placeholder is never typed as text.

use std::sync::Arc;
use std::time::Duration;

use anybot_screen::Screen;
use anybot_screen::test_support::FakeScreen;
use anybot_tools::test_support::{AcceptAll, setup};
use anybot_tools::{BoxFuture, FillInfo, Fills, PermitCheck, ToolContext, ToolOutput};
use serde_json::{Value, json};

use crate::support::Judge;

const VALUE: &str = "hunter2-real";

fn scene(address: &str) -> String {
    format!(
        r#"{{"width": 800, "height": 600, "start": "login", "screens": {{
  "login": {{ "program": "Google-chrome", "title": "Login • Instagram", "elements": [
    {{"key":"bar","role":"entry","name":"Address and search bar","rect":[100,40,500,30],"value":"{address}"}},
    {{"key":"user","role":"entry","name":"Mobile number, username or email","rect":[200,200,300,40]}},
    {{"key":"pass","role":"password text","name":"Password","rect":[200,260,300,40]}}
  ]}}
}}}}"#
    )
}

/// One login, number 7, for Instagram.
struct Safe;

impl Fills for Safe {
    fn info<'a>(
        &'a self,
        _ctx: &'a ToolContext,
        id: i64,
    ) -> BoxFuture<'a, Result<Option<FillInfo>, String>> {
        Box::pin(async move {
            Ok((id == 7).then(|| FillInfo {
                name: "Threads/IG".into(),
                kind: "login".into(),
                sites: vec!["https://www.instagram.com".into()],
            }))
        })
    }

    fn reveal<'a>(
        &'a self,
        _ctx: &'a ToolContext,
        _id: i64,
        field: &'a str,
        _purpose: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, String>> {
        Box::pin(async move { Ok((field == "password").then(|| VALUE.to_owned())) })
    }
}

struct Rig {
    fake: FakeScreen,
    judge: Arc<Judge>,
    run: Box<dyn Fn(Value) -> BoxFuture<'static, ToolOutput>>,
}

async fn rig(name: &str, address: &str, vault: bool) -> Rig {
    let fake = FakeScreen::new(&scene(address));
    let judge = Arc::new(Judge::default());
    let mut screen = Screen::new(Arc::new(fake.clone()), judge.clone()).with_settle(Duration::ZERO);
    if vault {
        screen = screen.with_fills(Arc::new(Safe));
    }
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let tool = screen.tools(&check).remove(0);
    let s = setup(name, 0).await;
    let run = Box::new(move |args: Value| -> BoxFuture<'static, ToolOutput> {
        let (tool, (ctx, stop)) = (tool.clone(), s.ctx("c1"));
        Box::pin(async move {
            let out = tool.run(args, ctx).await;
            drop(stop);
            out
        })
    });
    Rig { fake, judge, run }
}

/// What the gate was asked about filling the secret, if it was.
fn fill_asked(judge: &Judge) -> Option<Value> {
    judge.args().into_iter().find(|a| a["action"] == "fill")
}

// FR-sec-15
#[tokio::test]
async fn a_login_is_typed_into_the_field_on_its_own_site_and_never_shown() {
    let r = rig("screen-fill-listed", "instagram.com/accounts/login/", true).await;
    (r.run)(json!({"action": "screenshot"})).await;
    let out = (r.run)(json!({"action": "type", "name": "Password", "secret": 7})).await;
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(r.fake.typed("pass"), VALUE);
    assert!(!out.text.contains(VALUE), "{}", out.text);
    assert!(out.text.contains("Threads/IG"), "{}", out.text);
    let asked = fill_asked(&r.judge).unwrap_or_default();
    assert_eq!(asked["listed"], json!(true));
    assert_eq!(asked["secret"], json!(7));
    assert_eq!(asked["url"], json!("instagram.com/accounts/login/"));
}

// FR-sec-15
#[tokio::test]
async fn a_refused_fill_types_nothing() {
    let r = rig("screen-fill-refused", "instagram.com", true).await;
    (r.run)(json!({"action": "screenshot"})).await;
    *r.judge.deny.lock().unwrap() = Some("possible fake site".into());
    let out = (r.run)(json!({"action": "type", "name": "Password", "secret": 7})).await;
    assert!(
        out.is_error && out.text.contains("possible fake site"),
        "{}",
        out.text
    );
    assert_eq!(r.fake.typed("pass"), "");
}

// FR-sec-15
#[tokio::test]
async fn on_another_site_the_gate_is_told_it_is_not_listed() {
    let r = rig(
        "screen-fill-unlisted",
        "instagram.com.evil.test/login",
        true,
    )
    .await;
    (r.run)(json!({"action": "screenshot"})).await;
    (r.run)(json!({"action": "type", "name": "Password", "secret": 7})).await;
    // not listed: the real gate asks every time with a warning (gate's fill_action)
    let asked = fill_asked(&r.judge).unwrap_or_default();
    assert_eq!(asked["listed"], json!(false));
    assert_eq!(asked["url"], json!("instagram.com.evil.test/login"));
}

#[tokio::test]
async fn a_placeholder_is_never_typed_as_text() {
    let r = rig("screen-fill-placeholder", "instagram.com", true).await;
    (r.run)(json!({"action": "screenshot"})).await;
    let out = (r.run)(json!({"action": "type", "name": "Password", "text": "{{secret:7}}"})).await;
    assert!(out.is_error, "{}", out.text);
    assert!(out.text.contains("secret"), "{}", out.text);
    assert_eq!(r.fake.typed("pass"), "");
}

#[tokio::test]
async fn without_a_vault_or_a_field_nothing_is_typed() {
    let r = rig("screen-fill-novault", "instagram.com", false).await;
    (r.run)(json!({"action": "screenshot"})).await;
    let out = (r.run)(json!({"action": "type", "name": "Password", "secret": 7})).await;
    assert!(out.is_error && out.text.contains("秘密庫"), "{}", out.text);
    let r = rig("screen-fill-nofield", "instagram.com", true).await;
    let out = (r.run)(json!({"action": "type", "secret": 7})).await;
    assert!(out.is_error && out.text.contains("id"), "{}", out.text);
    let out = (r.run)(json!({"action": "type", "name": "Password", "secret": 9})).await;
    assert!(
        out.is_error && out.text.contains("vault_list"),
        "{}",
        out.text
    );
    assert_eq!(r.fake.typed("pass"), "");
}

mod bug_props {
    use super::*;
    use proptest::prelude::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static N: AtomicU32 = AtomicU32::new(0);

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(10))]

        // bug: 871d3a21
        #[test]
        fn a_secret_placeholder_anywhere_in_typed_text_is_refused_and_other_text_is_typed_as_it_is(
            before in "[a-z ]{0,6}", name in "[a-z0-9]{0,6}", after in "[a-z ]{0,6}", placeholder in any::<bool>(),
        ) {
            let text = if placeholder { format!("{before}{{{{secret:{name}}}}}{after}") } else { format!("{before}{name}{after}") };
            prop_assume!(!text.trim().is_empty());
            let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
            let k = N.fetch_add(1, Ordering::Relaxed);
            rt.block_on(async {
                let r = rig(&format!("screen-fill-prop{k}"), "instagram.com", true).await;
                (r.run)(json!({"action": "screenshot"})).await;
                let out = (r.run)(json!({"action": "type", "name": "Password", "text": text})).await;
                if placeholder {
                    prop_assert!(out.is_error, "{}", out.text);
                    prop_assert_eq!(r.fake.typed("pass"), "");
                } else {
                    prop_assert!(!out.is_error, "{}", out.text);
                    prop_assert_eq!(r.fake.typed("pass"), text);
                }
                Ok(())
            })?;
        }
    }
}

mod bug_props_look {
    use super::*;
    use proptest::prelude::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static N: AtomicU32 = AtomicU32::new(0);

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(10))]

        // bug: 8583c144
        #[test]
        fn an_element_number_without_a_look_first_does_nothing_and_after_one_it_acts(
            action in prop_oneof![Just("click"), Just("hover"), Just("long_press")],
            id in 1i64..4,
        ) {
            let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
            let k = N.fetch_add(1, Ordering::Relaxed);
            rt.block_on(async {
                let r = rig(&format!("screen-nolook-prop{k}"), "instagram.com", false).await;
                let out = (r.run)(json!({"action": action, "id": id})).await;
                prop_assert!(out.is_error && out.text.contains("編號是猜的"), "{}", out.text);
                prop_assert!(r.fake.acts().is_empty(), "acted on a guessed number");
                (r.run)(json!({"action": "screenshot"})).await;
                let out = (r.run)(json!({"action": action, "id": id})).await;
                prop_assert!(!out.is_error, "{}", out.text);
                prop_assert!(!r.fake.acts().is_empty());
                Ok(())
            })?;
        }
    }
}

#[tokio::test]
async fn a_field_the_secret_has_not_is_refused_and_no_address_still_types_after_asking() {
    let r = rig("screen-fill-badfield", "instagram.com", true).await;
    (r.run)(json!({"action": "screenshot"})).await;
    let out =
        (r.run)(json!({"action": "type", "name": "Password", "secret": 7, "field": "cvv"})).await;
    assert!(out.is_error && out.text.contains("cvv"), "{}", out.text);
    assert_eq!(r.fake.typed("pass"), "");
    // the browser shows no address: the gate is told it is not listed, and the person decides
    let r = rig("screen-fill-noaddress", "", true).await;
    (r.run)(json!({"action": "screenshot"})).await;
    (r.run)(json!({"action": "type", "name": "Password", "secret": 7})).await;
    let asked = fill_asked(&r.judge).unwrap_or_default();
    assert_eq!(asked["listed"], json!(false));
}

/// One saved card (number 8) and one address (9).
struct Wallet;

impl Fills for Wallet {
    fn info<'a>(
        &'a self,
        _ctx: &'a ToolContext,
        id: i64,
    ) -> BoxFuture<'a, Result<Option<FillInfo>, String>> {
        Box::pin(async move {
            let kind = if id == 8 { "card" } else { "contact" };
            Ok(Some(FillInfo {
                name: "我的".into(),
                kind: kind.into(),
                sites: Vec::new(),
            }))
        })
    }

    fn reveal<'a>(
        &'a self,
        _ctx: &'a ToolContext,
        _id: i64,
        field: &'a str,
        _purpose: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, String>> {
        Box::pin(async move { Ok(Some(format!("value of {field}"))) })
    }
}

/// Fill the saved `secret` on `fake` with `args`, after a look.
async fn fill_from_wallet(name: &str, fake: &FakeScreen, args: Value) -> ToolOutput {
    let judge = Arc::new(Judge::default());
    let screen = Screen::new(Arc::new(fake.clone()), judge)
        .with_settle(Duration::ZERO)
        .with_fills(Arc::new(Wallet));
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let tool = screen.tools(&check).remove(0);
    let s = setup(name, 0).await;
    let (ctx, _stop) = s.ctx("c1");
    tool.run(json!({"action": "screenshot"}), ctx.clone()).await;
    tool.run(args, ctx).await
}

// FR-sec-15: each kind of secret has its own fields, and which one is meant is not guessed
#[tokio::test]
async fn a_card_and_an_address_give_only_their_own_fields() {
    let fake = FakeScreen::new(&scene("shop.example"));
    let user = "Mobile number, username or email";
    for (secret, theirs, not) in [(8, "holder", "phone"), (9, "phone", "holder")] {
        let args =
            |field: &str| json!({"action": "type", "name": user, "secret": secret, "field": field});
        let out = fill_from_wallet("screen-fill-wrong", &fake, args(not)).await;
        assert!(out.is_error && out.text.contains(not), "{}", out.text);
        let out = fill_from_wallet("screen-fill-right", &fake, args(theirs)).await;
        assert!(!out.is_error, "{}", out.text);
        assert!(fake.typed("user").ends_with(&format!("value of {theirs}")));
    }
    let unsaid = json!({"action": "type", "name": user, "secret": 8});
    let out = fill_from_wallet("screen-fill-unsaid", &fake, unsaid).await;
    assert!(out.is_error, "{}", out.text);
}

// FR-scr-16: a saved value is not a way around the code only a person may read
#[tokio::test]
async fn a_secret_is_not_typed_into_the_field_of_a_picture_code() {
    let fake = FakeScreen::demo();
    fake.show("code");
    let args = json!({"action": "type", "name": "驗證碼", "secret": 9, "field": "phone"});
    let out = fill_from_wallet("screen-fill-code", &fake, args).await;
    assert!(
        out.is_error && out.text.contains("hand_over_computer"),
        "{}",
        out.text
    );
    assert!(fake.acts().is_empty());
}
