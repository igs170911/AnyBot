//! The desktops of their own, with fake screens standing for Xvfb displays.

use std::sync::atomic::{AtomicBool, AtomicUsize};

use anybot_tools::test_support::{AcceptAll, AllowAll, setup};
use serde_json::json;

use super::*;
use crate::test_support::FakeScreen;

/// Sets its flag when the desktop it keeps is closed.
struct Closed(Arc<AtomicBool>);

impl Drop for Closed {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// An opener of fake desktops (`:90`, `:91`…), counting them and knowing which were closed.
struct Fakes {
    opened: Arc<AtomicUsize>,
    closed: Arc<Mutex<Vec<Arc<AtomicBool>>>>,
    fakes: Arc<Mutex<Vec<FakeScreen>>>,
}

fn fakes(fail: bool) -> (Fakes, DeskOpener) {
    let f = Fakes {
        opened: Arc::default(),
        closed: Arc::default(),
        fakes: Arc::default(),
    };
    let (opened, closed, made) = (f.opened.clone(), f.closed.clone(), f.fakes.clone());
    let open: DeskOpener = Arc::new(move || {
        let (opened, closed, made) = (opened.clone(), closed.clone(), made.clone());
        Box::pin(async move {
            if fail {
                return Err(NotReady::new("own_desktop_failed"));
            }
            let n = opened.fetch_add(1, Ordering::SeqCst);
            let flag = Arc::new(AtomicBool::new(false));
            closed.lock().await.push(flag.clone());
            let fake = FakeScreen::demo();
            made.lock().await.push(fake.clone());
            Ok(Desk {
                backend: Arc::new(fake),
                name: format!(":{}", 90 + n),
                keep: Box::new(Closed(flag)),
            })
        })
    });
    (f, open)
}

fn parent(real: &FakeScreen, desks: Desks) -> Screen {
    Screen::new(Arc::new(real.clone()), Arc::new(AllowAll))
        .with_settle(Duration::ZERO)
        .with_desks(desks)
}

fn check() -> Arc<dyn PermitCheck> {
    Arc::new(AcceptAll)
}

fn click() -> Value {
    json!({"action": "click", "name": "Ready"})
}

#[tokio::test]
async fn a_bot_keeps_its_own_desktop_and_another_bot_gets_another() {
    let (f, open) = fakes(false);
    let desks = Desks::new(open);
    let real = FakeScreen::demo();
    let s = parent(&real, desks.clone());
    let a = setup("desks-keep", 0).await;
    let (ctx, _stop) = a.ctx("d1");
    let first = s.run_on_desk(click(), ctx, &check(), Some("小幫手")).await;
    let first = first
        .ok()
        .flatten()
        .unwrap_or_else(|| ToolOutput::error("not routed"));
    assert!(!first.is_error, "{}", first.text);
    assert!(
        first.text.contains(":90") && first.text.contains("小幫手"),
        "{}",
        first.text
    );
    // the next call goes there by itself, without words about it
    let (ctx, _stop) = a.ctx("d2");
    let again = s.run_on_desk(click(), ctx, &check(), None).await;
    assert!(
        again
            .ok()
            .flatten()
            .is_some_and(|o| !o.is_error && !o.text.contains(":90"))
    );
    assert_eq!(f.opened.load(Ordering::SeqCst), 1);
    // nothing reached the person's screen, both reached the desk
    assert!(real.acts().is_empty());
    assert_eq!(f.fakes.lock().await[0].acts().len(), 2);
    // another Bot without a desk and nobody to move aside for: not routed
    let other = anybot_tools::test_support::Setup {
        db: a.db.clone(),
        bot: a.bot + 1,
        thread: a.thread + 1,
    };
    let (ctx, _stop) = other.ctx("d3");
    assert!(matches!(
        s.run_on_desk(click(), ctx, &check(), None).await,
        Ok(None)
    ));
    let (ctx, _stop) = other.ctx("d4");
    let own = s.run_on_desk(click(), ctx, &check(), Some("x")).await;
    assert!(own.ok().flatten().is_some_and(|o| o.text.contains(":91")));
    assert_eq!(f.opened.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn the_live_view_of_a_conversation_shows_the_desktop_it_used() {
    let (_f, open) = fakes(false);
    let desks = Desks::new(open);
    let real = FakeScreen::demo();
    let s = parent(&real, desks.clone());
    let a = setup("desks-live", 0).await;
    assert!(desks.for_thread(a.thread).await.is_none());
    let (ctx, _stop) = a.ctx("l1");
    let _ = s.run_on_desk(click(), ctx, &check(), Some("x")).await;
    let (key, _) = desks
        .for_thread(a.thread)
        .await
        .unwrap_or((0, Arc::new(real)));
    // a key no machine has
    assert!(key < 0);
    assert!(desks.for_thread(a.thread + 9).await.is_none());
}

#[tokio::test]
async fn an_unused_desktop_is_closed_and_all_are_closed_at_the_end() {
    let (f, open) = fakes(false);
    let desks = Desks::new(open).with_idle(Duration::from_secs(2));
    let s = parent(&FakeScreen::demo(), desks.clone());
    let a = setup("desks-idle", 0).await;
    let (ctx, _stop) = a.ctx("i1");
    let _ = s.run_on_desk(click(), ctx, &check(), Some("x")).await;
    assert_eq!(desks.close_idle().await, 1);
    tokio::time::sleep(Duration::from_millis(2100)).await;
    assert_eq!(desks.close_idle().await, 0);
    assert!(f.closed.lock().await[0].load(Ordering::SeqCst));
    // a closed desktop is opened again when needed
    let (ctx, _stop) = a.ctx("i2");
    assert!(matches!(
        s.run_on_desk(click(), ctx, &check(), None).await,
        Ok(None)
    ));
    let (ctx, _stop) = a.ctx("i3");
    let _ = s.run_on_desk(click(), ctx, &check(), Some("x")).await;
    desks.close_all().await;
    assert!(f.closed.lock().await[1].load(Ordering::SeqCst));
}

#[tokio::test]
async fn the_sweeper_closes_an_idle_desktop_by_itself() {
    let (f, open) = fakes(false);
    let desks = Desks::new(open).with_idle(Duration::from_millis(30));
    let s = parent(&FakeScreen::demo(), desks.clone());
    let a = setup("desks-sweep", 0).await;
    let (ctx, _stop) = a.ctx("w1");
    let _ = s.run_on_desk(click(), ctx, &check(), Some("x")).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(f.closed.lock().await[0].load(Ordering::SeqCst));
}

#[tokio::test]
async fn a_desktop_that_cannot_be_opened_says_why() {
    let (_f, open) = fakes(true);
    let s = parent(&FakeScreen::demo(), Desks::new(open));
    let a = setup("desks-fail", 0).await;
    let (ctx, _stop) = a.ctx("f1");
    let out = s.run_on_desk(click(), ctx, &check(), Some("x")).await;
    assert!(matches!(out, Err(n) if n.code == "own_desktop_failed"));
}

#[tokio::test]
async fn a_hands_computer_tool_goes_to_the_own_desktop_when_the_host_says_so() {
    let (f, open) = fakes(false);
    let real = FakeScreen::demo();
    let s = parent(&real, Desks::new(open));
    let tool = s.desk_tools(&check()).remove(0);
    assert_eq!(tool.name(), "computer");
    // wrapped for the desks and the permits, its calls still go one at a time (a wrapper that dropped it let three
    // `type` calls of one step type into each other's fields, 12-11)
    assert!(tool.one_at_a_time());
    assert!(
        s.tools(&check()).iter().all(|t| t.one_at_a_time()),
        "computer and hand_over_computer"
    );
    let a = setup("desks-hand", 0).await;
    let (ctx, _stop) = a.ctx("h1");
    assert!(!tool.run(click(), ctx).await.is_error);
    assert_eq!(real.acts().len(), 1);
    let (ctx, _stop) = a.ctx("h2");
    let mut args = click();
    args["desk"] = json!("小幫手");
    let out = tool.run(args, ctx).await;
    assert!(out.text.contains("小幫手"), "{}", out.text);
    assert_eq!((real.acts().len(), f.opened.load(Ordering::SeqCst)), (1, 1));
    // a computer without desktops of its own has only the plain tool
    let plain = Screen::new(Arc::new(real.clone()), Arc::new(AllowAll));
    assert!(plain.desks().is_none());
    assert_eq!(plain.desk_tools(&check()).len(), 1);
}

#[tokio::test]
async fn a_desktop_asked_for_twice_is_opened_once() {
    let (f, open) = fakes(false);
    let desks = Desks::new(open);
    let s = parent(&FakeScreen::demo(), desks.clone());
    let first = desks.open_for(&s, 7, 1).await.map(|(_, name)| name);
    // two steps of the same Bot asking at once: the second finds the first one's desktop
    let again = desks.open_for(&s, 7, 2).await.map(|(_, name)| name);
    assert_eq!(first, Ok(":90".to_owned()));
    assert_eq!(again, first);
    assert_eq!(f.opened.load(Ordering::SeqCst), 1);
    // and it counts as used by the conversation that asked last
    assert!(desks.screen_of(7, 2).await.is_some());
    assert!(desks.screen_of(8, 2).await.is_none());
}

#[tokio::test]
async fn a_hands_tool_is_the_computer_tool_to_the_model_and_says_why_no_desktop_opened() {
    let (_f, open) = fakes(true);
    let real = FakeScreen::demo();
    let s = parent(&real, Desks::new(open));
    let routed = s.desk_tools(&check()).remove(0);
    let plain = computer_of(&s, &check());
    assert_eq!(routed.description(), plain.description());
    assert_eq!(routed.schema(), plain.schema());
    assert_eq!(routed.category(), Some("screen"));
    assert_eq!(routed.notes().len(), plain.notes().len());
    // the host asks for a desktop of its own and none can be opened: nothing is done on the person's screen
    let a = setup("desks-hand-fail", 0).await;
    let (ctx, _stop) = a.ctx("h1");
    let mut args = click();
    args["desk"] = json!("x");
    let out = routed.run(args, ctx).await;
    assert!(out.is_error);
    assert_eq!(
        out.text,
        words::not_ready(&NotReady::new("own_desktop_failed"))
    );
    assert!(real.acts().is_empty());
}

#[test]
fn a_desk_routed_tool_keeps_the_items_field_of_what_it_wraps() {
    let (_f, open) = fakes(false);
    let real = FakeScreen::demo();
    let s = parent(&real, Desks::new(open));
    let tool = DeskRouted {
        inner: Arc::new(anybot_tools::test_support::StepsTool),
        screen: s,
        check: check(),
    };
    assert_eq!(tool.items_field(&json!({})), Some("steps"));
}
