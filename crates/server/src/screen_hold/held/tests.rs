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
struct World {
    fake: FakeScreen,
    tool: Arc<dyn Tool>,
    hold: ScreenHold,
    mine: Setup,
    other: Setup,
}

async fn world(name: &str, hold: ScreenHold) -> World {
    let fake = FakeScreen::demo();
    let screen =
        Screen::new(Arc::new(fake.clone()), Arc::new(AllowAll)).with_settle(Duration::ZERO);
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let tool = HeldComputer::wrap(screen.tools(&check).remove(0), &hold);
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
    async fn call(&self, who: &Setup, args: Value) -> ToolOutput {
        let (ctx, _stop) = who.ctx("c1");
        self.tool.run(args, ctx).await
    }
}

fn click() -> Value {
    json!({"action": "click", "name": "Ready"})
}

// FR-scr-13
#[tokio::test]
async fn a_second_thread_is_kept_off_but_may_look() {
    let w = world("hold-second", ScreenHold::default()).await;
    assert!(!w.call(&w.mine, click()).await.is_error);
    // the same conversation goes on
    assert!(!w.call(&w.mine, click()).await.is_error);
    let looked = w.call(&w.other, json!({"action": "screenshot"})).await;
    assert!(!looked.is_error, "{}", looked.text);
    let blocked = w.call(&w.other, click()).await;
    assert!(
        blocked.is_error && blocked.text.contains("使用中"),
        "{}",
        blocked.text
    );
    assert_eq!(w.fake.acts().len(), 2);
}

// FR-scr-13, FR-thr-4
#[tokio::test]
async fn the_screen_is_free_when_the_turn_ends() {
    let w = world("hold-turn", ScreenHold::default()).await;
    assert!(!w.call(&w.mine, click()).await.is_error);
    assert!(w.call(&w.other, click()).await.is_error);
    w.hold.turn_ended(w.mine.bot, w.mine.thread);
    let now = w.call(&w.other, click()).await;
    assert!(!now.is_error, "{}", now.text);
    // and the first one is the one kept off now
    assert!(w.call(&w.mine, click()).await.is_error);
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
struct Hands(std::sync::Mutex<Vec<(i64, String)>>);

impl Machines for Hands {
    fn remote(&self, _tool: &str) -> bool {
        true
    }
    fn run<'a>(
        &'a self,
        machine: i64,
        tool: &'a str,
        _args: Value,
        _ctx: ToolContext,
    ) -> BoxFuture<'a, ToolOutput> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((machine, tool.to_owned()));
        Box::pin(async { ToolOutput::ok("done on the hand") })
    }
}

/// The same hands, seen from the test and from the hold.
struct Shared(Arc<Hands>);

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

// FR-thr-4, FR-scr-13
#[tokio::test]
async fn two_threads_take_turns_on_a_hand_screen() {
    let w = world("hold-hand", ScreenHold::default()).await;
    let hands = Arc::new(Hands::default());
    let held = HeldMachines::new(Shared(hands.clone()), &w.hold);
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
    assert!(run(&w.other, 2, "computer", click()).await.is_error);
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
