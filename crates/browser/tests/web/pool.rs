//! Profiles, tabs and the end of a turn against a real browser (FR-br-2 to FR-br-4, NFR-br-4).
//! Covers `pool` and `pool/turns` (the end of a turn closes tabs and the browser).

use std::sync::Arc;
use std::time::Duration;

use anybot_browser::{Browser, Error};
use anybot_store::{NewEvent, Target};
use anybot_tools::PermitCheck;
use anybot_tools::test_support::{AcceptAll, setup};
use serde_json::json;

use super::common::{Call, Recorder, Site, browser_of, browser_or_skip, ok, second_ctx};

const WAIT: Duration = Duration::from_secs(12);

async fn cookie(
    browser: &Browser,
    ctx: &anybot_tools::ToolContext,
    site: &Site,
    path: &str,
) -> String {
    let profile = ok(browser.profile_for(ctx, None).await, "profile");
    let page = ok(browser.new_page(ctx, &profile).await, "new page");
    ok(page.navigate(&site.url(path), WAIT).await, "navigate");
    let v = ok(page.evaluate("document.cookie").await, "cookie");
    browser.close_page(ctx, &page).await;
    v.as_str().unwrap_or_default().to_owned()
}

// NFR-br-4
// INV-br-5
#[tokio::test]
async fn one_bots_cookie_is_not_visible_to_another_bot() {
    let Some(exe) = browser_or_skip("one_bots_cookie_is_not_visible_to_another_bot") else {
        return;
    };
    let s = setup("pool-cookie", 0).await;
    let site = Site::start().await;
    let browser = browser_of(&s, exe);
    let (a, _stop) = s.ctx("call-a");
    let b = second_ctx(&s).await;
    assert_eq!(cookie(&browser, &a, &site, "set-cookie").await, "sid=A1");
    assert_eq!(cookie(&browser, &a, &site, "index.html").await, "sid=A1");
    assert_eq!(cookie(&browser, &b, &site, "index.html").await, "");
    let pa = browser.profile_for(&a, None).await.unwrap();
    let pb = browser.profile_for(&b, None).await.unwrap();
    assert_ne!(pa.id, pb.id);
    assert_eq!(browser.running().await, 2);
}

// FR-br-4
#[tokio::test]
async fn the_browser_closes_when_the_turn_ends_and_the_login_stays() {
    let Some(exe) = browser_or_skip("the_browser_closes_when_the_turn_ends_and_the_login_stays")
    else {
        return;
    };
    let s = setup("pool-end", 0).await;
    let site = Site::start().await;
    let browser = browser_of(&s, exe);
    let (ctx, _stop) = s.ctx("call-1");
    assert_eq!(cookie(&browser, &ctx, &site, "set-cookie").await, "sid=A1");
    // the tab was closed by the call; a tab left open is closed with the turn
    let profile = browser.profile_for(&ctx, None).await.unwrap();
    browser.new_page(&ctx, &profile).await.unwrap();
    assert_eq!(browser.running().await, 1);
    browser.end_turn(anybot_browser::Owner::of(&ctx)).await;
    assert_eq!(browser.running().await, 0, "nothing else uses it");
    assert!(browser.page(&ctx, None).await.is_err());
    // a new browser on the same profile folder still has the cookie
    assert_eq!(cookie(&browser, &ctx, &site, "index.html").await, "sid=A1");
}

// FR-br-4
#[tokio::test]
async fn with_the_setting_off_the_tabs_close_but_the_browser_stays() {
    let Some(exe) = browser_or_skip("with_the_setting_off_the_tabs_close_but_the_browser_stays")
    else {
        return;
    };
    let s = setup("pool-keep", 0).await;
    let browser = browser_of(&s, exe);
    ok(
        s.db.set_setting(
            "browser.close_when_done",
            Target::System,
            json!(false),
            "test",
        )
        .await,
        "set",
    );
    let (ctx, _stop) = s.ctx("call-1");
    let profile = browser.profile_for(&ctx, None).await.unwrap();
    browser.new_page(&ctx, &profile).await.unwrap();
    browser.end_turn(anybot_browser::Owner::of(&ctx)).await;
    assert_eq!(browser.running().await, 1);
    assert!(browser.tabs(&ctx).await.is_empty());
}

// FR-br-3
#[tokio::test]
async fn a_turn_sees_only_its_own_tabs_and_the_least_used_one_is_closed_over_the_limit() {
    let Some(exe) = browser_or_skip("a_turn_sees_only_its_own_tabs") else {
        return;
    };
    let s = setup("pool-tabs", 0).await;
    let site = Site::start().await;
    let browser = browser_of(&s, exe);
    ok(
        s.db.set_setting("browser.max_tabs", Target::System, json!(2), "test")
            .await,
        "set",
    );
    let (ctx, _stop) = s.ctx("call-1");
    let profile = browser.profile_for(&ctx, None).await.unwrap();
    for page in ["index.html", "form.html", "next.html"] {
        let p = browser.new_page(&ctx, &profile).await.unwrap();
        p.navigate(&site.url(page), WAIT).await.unwrap();
    }
    let tabs = browser.tabs(&ctx).await;
    assert_eq!(tabs.len(), 2, "the first tab was closed");
    assert_eq!(tabs[0].title, "Form page");
    assert!(tabs[1].current && tabs[1].title == "Next page");
    // the first tab (number 1) can be picked and becomes the current one
    let p = browser.page(&ctx, Some(1)).await.unwrap();
    assert_eq!(p.url_title().await.1, "Form page");
    assert!(browser.tabs(&ctx).await[0].current);
    assert!(matches!(
        browser.page(&ctx, Some(3)).await,
        Err(Error::NoSuchTab(3))
    ));
    // another turn of the same thread sees nothing of this
    let mut next = ctx.clone();
    next.turn_id = 2;
    assert!(matches!(browser.page(&next, None).await, Err(Error::NoTab)));
    assert!(browser.tabs(&next).await.is_empty());
    browser.end_turn(anybot_browser::Owner::of(&ctx)).await;
}

// FR-br-2
#[tokio::test]
async fn a_bot_may_only_pick_a_profile_given_to_it() {
    let s = setup("pool-pick", 0).await;
    let browser = Browser::new(
        s.db.clone(),
        std::sync::Arc::new(anybot_tools::test_support::AllowAll),
    );
    let (ctx, _stop) = s.ctx("call-1");
    let own = browser.profile_for(&ctx, None).await.unwrap();
    assert_eq!(
        browser.profile_for(&ctx, Some(&own.name)).await.unwrap(),
        own
    );
    let shop = s.db.create_browser_profile("Shop").await.unwrap();
    let e = browser.profile_for(&ctx, Some("Shop")).await.unwrap_err();
    assert!(matches!(e, Error::NotAssigned(_)));
    s.db.set_browser_profile_bots(shop.id, vec![ctx.bot_id])
        .await
        .unwrap();
    assert_eq!(browser.profile_for(&ctx, Some("Shop")).await.unwrap(), shop);
    assert_eq!(
        browser.profile_for(&ctx, None).await.unwrap(),
        own,
        "the default stays"
    );
}

// FR-br-4
#[tokio::test]
async fn the_turn_ended_event_closes_the_browser_by_itself() {
    let Some(exe) = browser_or_skip("the_turn_ended_event_closes_the_browser_by_itself") else {
        return;
    };
    let s = setup("pool-event", 0).await;
    let browser = browser_of(&s, exe);
    let (ctx, _stop) = s.ctx("call-1");
    let profile = browser.profile_for(&ctx, None).await.unwrap();
    browser.new_page(&ctx, &profile).await.unwrap();
    let mut e = NewEvent::new("turn.ended", "bot", r#"{"reason":"done","usage":{}}"#);
    e.bot_id = Some(ctx.bot_id);
    e.thread_id = Some(ctx.thread_id);
    e.turn_id = Some(ctx.turn_id);
    ok(s.db.append(e).await, "append");
    for _ in 0..100 {
        if browser.running().await == 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(browser.running().await, 0, "the browser should have closed");
}

// FR-br-4: a hand has no events of its own, there the tool is told that the turn is over
#[tokio::test]
async fn telling_the_tool_that_a_turn_is_over_closes_its_tabs_and_no_others() {
    let Some(exe) = browser_or_skip("telling_the_tool_that_a_turn_is_over") else {
        return;
    };
    let s = setup("pool-told", 0).await;
    let browser = browser_of(&s, exe);
    let (ctx, _stop) = s.ctx("call-1");
    let profile = ok(browser.profile_for(&ctx, None).await, "profile");
    ok(browser.new_page(&ctx, &profile).await, "new page");
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let tool = browser.tools(&check).remove(0);
    tool.turn_ended(ctx.bot_id, ctx.thread_id, ctx.turn_id + 1)
        .await;
    assert_eq!(browser.running().await, 1);
    tool.turn_ended(ctx.bot_id, ctx.thread_id, ctx.turn_id)
        .await;
    assert_eq!(browser.running().await, 0);
}

/// Whether any process still has `needle` in its command line.
fn process_with(needle: &str) -> bool {
    let out = std::process::Command::new("ps")
        .args(["-Ao", "args="])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    out.contains(needle)
}

// when the program stops, the browsers it started stop with it
#[tokio::test]
async fn shutting_down_quits_every_running_browser() {
    let Some(exe) = browser_or_skip("shutting_down_quits_every_running_browser") else {
        return;
    };
    let s = setup("pool-shutdown", 0).await;
    let browser = browser_of(&s, exe);
    let (ctx, _stop) = s.ctx("call-1");
    let profile = ok(browser.profile_for(&ctx, None).await, "profile");
    ok(browser.new_page(&ctx, &profile).await, "new page");
    assert_eq!(browser.running().await, 1);
    // the profile folder has the data folder's own name in it, wherever this machine's browser keeps it
    let data = anybot_tools::paths::data_dir(&s.db);
    let marker = data.file_name().unwrap().to_string_lossy().into_owned();
    assert!(process_with(&marker));
    browser.shutdown_all().await;
    assert_eq!(browser.running().await, 0);
    let began = std::time::Instant::now();
    while process_with(&marker) && began.elapsed() < Duration::from_secs(5) {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(!process_with(&marker));
}

// INV-show-2: what the person holds outlives the turns of the Bot, and closes when they give it back
#[tokio::test]
async fn the_browser_the_person_holds_stays_open_after_the_turn_and_closes_with_them() {
    let Some(exe) = browser_or_skip(
        "the_browser_the_person_holds_stays_open_after_the_turn_and_closes_with_them",
    ) else {
        return;
    };
    let gate = Recorder::new("");
    let c = Call::with_gate("pool-held", exe, gate.clone()).await;
    let site = Site::start().await;
    let (b, bot, thread) = (c.browser(), c.setup.bot, c.setup.thread);
    let at = || async { b.live_page(thread).await.unwrap().url_title().await.0 };
    let out = c
        .run(json!({"action": "open", "url": site.url("next.html")}))
        .await;
    assert!(!out.is_error, "{}", out.text);

    // held in the middle of a turn: the turn's tab goes on as the person's
    ok(b.hold(bot, thread).await, "hold");
    c.end().await;
    assert!(b.is_taken(thread) && b.is_held(thread));
    assert!(at().await.ends_with("/next.html"));
    b.let_go(bot, thread).await;
    assert!(!b.is_taken(thread) && !b.is_held(thread));
    assert_eq!(b.running().await, 0);

    // held after the turn: a tab of their own, on the page the Bot was on
    ok(b.hold(bot, thread).await, "hold again");
    assert!(at().await.ends_with("/next.html"));
    // an address they type there is their act: no card for them to press
    let asked = gate.asked().len();
    let typed = json!({"type": "nav", "op": "go", "url": site.url("long.html")});
    ok(b.input(thread, &typed).await, "go");
    assert!(at().await.ends_with("/long.html"));
    assert_eq!(gate.asked().len(), asked, "{:?}", gate.asked());
    let bad = json!({"type": "nav", "op": "go", "url": "file:///etc/passwd"});
    assert!(b.input(thread, &bad).await.is_err());
    b.let_go(bot, thread).await;
    assert!(b.live_page(thread).await.is_none());
    assert_eq!(b.running().await, 0);
}
