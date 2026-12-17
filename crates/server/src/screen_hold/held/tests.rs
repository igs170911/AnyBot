//! The computer tool and the hands behind the hold, against the fake screen and a stand-in for the hands.

use std::sync::Arc;
use std::time::Duration;

use anybot_screen::Screen;
use anybot_screen::test_support::FakeScreen;
use anybot_store::NewBot;
use anybot_tools::test_support::{AcceptAll, AllowAll, Setup, setup};
use anybot_tools::{BoxFuture, Curator, Machines, PermitCheck, Tool, ToolContext, ToolOutput};
use serde_json::{Value, json};

use super::{HeldComputer, HeldMachines};
use crate::screen_hold::ScreenHold;

/// Two conversations (of two Bots) and a fake screen with the computer tool behind a hold.
pub(super) struct World {
    pub(super) fake: FakeScreen,
    pub(super) tool: Arc<dyn Tool>,
    pub(super) hold: ScreenHold,
    pub(super) mine: Setup,
    pub(super) other: Setup,
}

pub(super) async fn world(name: &str, hold: ScreenHold) -> World {
    let fake = FakeScreen::demo();
    world_on(name, hold, &fake, |s| s).await
}

/// The same, with `more` done to the screen first (desktops of their own).
pub(super) async fn world_on(
    name: &str,
    hold: ScreenHold,
    fake: &FakeScreen,
    more: impl FnOnce(Screen) -> Screen,
) -> World {
    let fake = fake.clone();
    let screen =
        more(Screen::new(Arc::new(fake.clone()), Arc::new(AllowAll)).with_settle(Duration::ZERO));
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let tool = HeldComputer::wrap(screen.tools(&check).remove(0), &hold, &screen, &check);
    let mine = setup(name, 0).await;
    let bot = mine
        .db
        .create_bot(NewBot {
            name: "第二個".into(),
            description: String::new(),
            instructions: String::new(),
            face: anybot_core::face_from_name("第二個"),
            pinned: false,
            sort: None,
            group_id: None,
        })
        .await
        .map_or(0, |b| b.id);
    let thread = mine
        .db
        .thread_for_bot(bot)
        .await
        .ok()
        .flatten()
        .map_or(0, |t| t.id);
    let other = Setup {
        db: mine.db.clone(),
        bot,
        thread,
    };
    World {
        fake,
        tool,
        hold,
        mine,
        other,
    }
}

impl World {
    pub(super) async fn call(&self, who: &Setup, args: Value) -> ToolOutput {
        let (ctx, _stop) = who.ctx("c1");
        self.tool.run(args, ctx).await
    }
}

pub(super) fn click() -> Value {
    json!({"action": "click", "name": "Ready"})
}

// FR-scr-13
#[tokio::test]
async fn a_second_thread_waits_in_line_but_may_look() {
    let w = Arc::new(world("hold-second", ScreenHold::default()).await);
    assert!(!w.call(&w.mine, click()).await.is_error);
    // the same conversation goes on
    assert!(!w.call(&w.mine, click()).await.is_error);
    let looked = w.call(&w.other, json!({"action": "screenshot"})).await;
    assert!(!looked.is_error, "{}", looked.text);
    let waiting = {
        let w = w.clone();
        tokio::spawn(async move { w.call(&w.other, click()).await })
    };
    let_it_wait().await;
    assert!(!waiting.is_finished());
    assert_eq!(w.fake.acts().len(), 2);
    // the first one's turn ends: the one in line goes at once
    w.hold.turn_ended(w.mine.bot, w.mine.thread);
    let went = waiting.await.unwrap_or_else(|_| ToolOutput::error("lost"));
    assert!(!went.is_error, "{}", went.text);
    assert_eq!(w.fake.acts().len(), 3);
}

// FR-scr-13, FR-thr-4
#[tokio::test]
async fn two_bots_of_one_group_conversation_pass_the_screen_without_waiting() {
    let w = world("hold-group", ScreenHold::default()).await;
    // a meeting room is one conversation: the second Bot speaks in the first one's thread
    let second = Setup {
        db: w.mine.db.clone(),
        bot: w.other.bot,
        thread: w.mine.thread,
    };
    assert!(!w.call(&w.mine, click()).await.is_error);
    let next = tokio::time::timeout(Duration::from_secs(2), w.call(&second, click())).await;
    assert!(next.is_ok_and(|o| !o.is_error));
    assert!(!w.call(&w.mine, click()).await.is_error);
    assert_eq!(w.fake.acts().len(), 3);
}

// FR-scr-13
#[tokio::test]
async fn the_screen_is_free_when_the_other_conversation_has_been_quiet_long_enough() {
    let w = world(
        "hold-quiet",
        ScreenHold::default().with_lease(Duration::ZERO),
    )
    .await;
    assert!(!w.call(&w.mine, click()).await.is_error);
    assert!(!w.call(&w.other, click()).await.is_error);
}

/// The hands: records what reached a hand.
#[derive(Default)]
pub(super) struct Hands(pub(super) std::sync::Mutex<Vec<(i64, String, Value)>>);

impl Machines for Hands {
    fn remote(&self, _tool: &str) -> bool {
        true
    }
    fn run<'a>(
        &'a self,
        machine: i64,
        tool: &'a str,
        args: Value,
        _ctx: ToolContext,
    ) -> BoxFuture<'a, ToolOutput> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((machine, tool.to_owned(), args));
        Box::pin(async { ToolOutput::ok("done on the hand") })
    }
}

/// The same hands, seen from the test and from the hold.
pub(super) struct Shared(pub(super) Arc<Hands>);

impl Machines for Shared {
    fn remote(&self, tool: &str) -> bool {
        self.0.remote(tool)
    }
    fn run<'a>(
        &'a self,
        machine: i64,
        tool: &'a str,
        args: Value,
        ctx: ToolContext,
    ) -> BoxFuture<'a, ToolOutput> {
        self.0.run(machine, tool, args, ctx)
    }
}

pub(super) fn browser_of(w: &World) -> anybot_browser::Browser {
    anybot_browser::Browser::new(w.mine.db.clone(), Arc::new(AllowAll))
}

// FR-br-14
#[tokio::test]
async fn the_browser_of_a_hand_waits_while_the_person_drives_its_tab() {
    let w = world("hold-hand-tab", ScreenHold::default()).await;
    let hands = Arc::new(Hands::default());
    let browser = browser_of(&w);
    let held = Arc::new(HeldMachines::new(Shared(hands.clone()), &w.hold, &browser));
    browser.set_taken(w.mine.thread, true);
    let (ctx, _stop) = w.mine.ctx("b1");
    let waiting = {
        let held = held.clone();
        tokio::spawn(async move { held.run(2, "browser", json!({}), ctx).await.is_error })
    };
    let_it_wait().await;
    assert!(!waiting.is_finished());
    assert_eq!(hands.0.lock().map(|h| h.len()).unwrap_or(9), 0);
    browser.set_taken(w.mine.thread, false);
    assert_eq!(waiting.await.ok(), Some(false));
    assert_eq!(hands.0.lock().map(|h| h.len()).unwrap_or(0), 1);
}

// FR-thr-4, FR-scr-13
#[tokio::test]
async fn two_threads_take_turns_on_a_hand_screen() {
    let w = world("hold-hand", ScreenHold::default()).await;
    let hands = Arc::new(Hands::default());
    let held = HeldMachines::new(Shared(hands.clone()), &w.hold, &browser_of(&w));
    let run = |who: &Setup, machine: i64, tool: &'static str, args: Value| {
        let (ctx, stop) = who.ctx("h1");
        let held = &held;
        async move {
            let out = held.run(machine, tool, args, ctx).await;
            drop(stop);
            out
        }
    };
    assert!(!run(&w.mine, 2, "computer", click()).await.is_error);
    // the other conversation waits in line for that hand's screen
    let early = tokio::time::timeout(
        Duration::from_millis(100),
        run(&w.other, 2, "computer", click()),
    )
    .await;
    assert!(early.is_err());
    // looking, another tool and another hand are not kept off
    assert!(
        !run(&w.other, 2, "computer", json!({"action": "screenshot"}))
            .await
            .is_error
    );
    assert!(!run(&w.other, 2, "shell", json!({})).await.is_error);
    assert!(!run(&w.other, 3, "computer", click()).await.is_error);
    w.hold.turn_ended(w.mine.bot, w.mine.thread);
    assert!(!run(&w.other, 2, "computer", click()).await.is_error);
    let reached = hands.0.lock().map(|h| h.len()).unwrap_or(0);
    assert_eq!(reached, 5);
}

/// Wait until the call has had time to reach its wait.
pub(super) async fn let_it_wait() {
    tokio::time::sleep(Duration::from_millis(100)).await;
}

// NFR-scr-3
#[tokio::test]
async fn nothing_reaches_the_screen_while_the_person_drives() {
    let w = Arc::new(world("hold-driven", ScreenHold::default()).await);
    w.hold.set_taken(anybot_store::HOST_ID, true);
    // looking goes on
    let looked = w.call(&w.mine, json!({"action": "screenshot"})).await;
    assert!(!looked.is_error, "{}", looked.text);
    let waiting = {
        let w = w.clone();
        tokio::spawn(async move { w.call(&w.mine, click()).await })
    };
    let_it_wait().await;
    assert!(!waiting.is_finished());
    assert!(w.fake.acts().is_empty());
    // the Bot's step is not done when it is handed back
    w.hold.set_taken(anybot_store::HOST_ID, false);
    let out = waiting.await.unwrap_or_else(|_| ToolOutput::error("lost"));
    assert!(!out.is_error);
    assert!(out.text.contains("screenshot"), "{}", out.text);
    assert!(w.fake.acts().is_empty());
}

// FR-scr-15
#[tokio::test]
async fn after_giving_back_the_bot_looks_again_and_then_acts() {
    let w = Arc::new(world("hold-back", ScreenHold::default()).await);
    w.hold.set_taken(anybot_store::HOST_ID, true);
    let waiting = {
        let w = w.clone();
        tokio::spawn(async move { w.call(&w.mine, click()).await })
    };
    let_it_wait().await;
    w.hold.set_taken(anybot_store::HOST_ID, false);
    let told = waiting.await.unwrap_or_else(|_| ToolOutput::error("lost"));
    assert!(told.text.contains("使用者剛剛自己操作過"));
    assert!(
        !w.call(&w.mine, json!({"action": "screenshot"}))
            .await
            .is_error
    );
    assert!(!w.call(&w.mine, click()).await.is_error);
    assert_eq!(w.fake.acts().len(), 1);
}

// FR-scr-15
#[tokio::test]
async fn the_stop_button_ends_the_wait_for_the_person() {
    let w = world("hold-stop", ScreenHold::default()).await;
    w.hold.set_taken(anybot_store::HOST_ID, true);
    let (ctx, stop) = w.mine.ctx("c1");
    let waiting = w.tool.run(click(), ctx);
    let _ = stop.send(true);
    let out = tokio::time::timeout(Duration::from_secs(5), waiting).await;
    assert!(out.is_ok_and(|o| o.is_error));
    assert!(w.hold.is_taken(anybot_store::HOST_ID));
}

#[test]
fn the_held_computer_tool_still_runs_its_calls_one_at_a_time() {
    let screen = Screen::new(Arc::new(FakeScreen::demo()), Arc::new(AllowAll));
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let tool = HeldComputer::wrap(
        screen.tools(&check).remove(0),
        &ScreenHold::default(),
        &screen,
        &check,
    );
    assert!(tool.one_at_a_time());
}

#[test]
fn the_held_computer_tool_keeps_the_items_field_of_what_it_wraps() {
    let screen = Screen::new(Arc::new(FakeScreen::demo()), Arc::new(AllowAll));
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let inner: Arc<dyn Tool> = Arc::new(anybot_tools::test_support::StepsTool);
    let tool = HeldComputer::wrap(inner, &ScreenHold::default(), &screen, &check);
    assert_eq!(tool.items_field(&json!({})), Some("steps"));
}
