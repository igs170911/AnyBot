//! A Bot that finds another conversation on the screen works on a desktop of its own (fake ones here; the real
//! Xvfb ones are in the screen crate's tests and the desktop evaluation).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use anybot_screen::test_support::FakeScreen;
use anybot_screen::{Desk, DeskOpener, Desks};
use anybot_tools::{Curator, Machines, ToolOutput};
use serde_json::json;

use super::HeldMachines;
use super::tests::{Hands, Shared, browser_of, click, let_it_wait, world, world_on};
use crate::screen_hold::ScreenHold;

/// Fake desktops `:90`, `:91`…, and the fake screens they are.
fn opener(made: &Arc<std::sync::Mutex<Vec<FakeScreen>>>) -> DeskOpener {
    let made = made.clone();
    let n = Arc::new(AtomicUsize::new(0));
    Arc::new(move || {
        let (made, n) = (made.clone(), n.clone());
        Box::pin(async move {
            let fake = FakeScreen::demo();
            made.lock().map(|mut m| m.push(fake.clone())).ok();
            Ok(Desk {
                backend: Arc::new(fake),
                name: format!(":{}", 90 + n.fetch_add(1, Ordering::SeqCst)),
                keep: Box::new(()),
            })
        })
    })
}

// FR-scr-13
#[tokio::test]
async fn a_second_conversation_works_on_a_desktop_of_its_own_instead_of_waiting() {
    let made = Arc::new(std::sync::Mutex::new(Vec::new()));
    let real = FakeScreen::demo();
    let desks = Desks::new(opener(&made));
    let w = world_on("desk-second", ScreenHold::default(), &real, |s| {
        s.with_desks(desks)
    })
    .await;
    assert!(!w.call(&w.mine, click()).await.is_error);
    let out = tokio::time::timeout(std::time::Duration::from_secs(5), w.call(&w.other, click()))
        .await
        .unwrap_or_else(|_| ToolOutput::error("it waited"));
    assert!(!out.is_error, "{}", out.text);
    // it is told where it is and who has the person's screen
    assert!(out.text.contains(":90"), "{}", out.text);
    let first = w
        .mine
        .db
        .get_bot(w.mine.bot)
        .await
        .ok()
        .flatten()
        .map(|b| b.name)
        .unwrap_or_default();
    assert!(out.text.contains(&first), "{}", out.text);
    assert_eq!(real.acts().len(), 1);
    // and it stays there, also when the person's screen is free again
    w.hold.turn_ended(w.mine.bot, w.mine.thread);
    let again = w.call(&w.other, click()).await;
    assert!(
        !again.is_error && !again.text.contains(":90"),
        "{}",
        again.text
    );
    assert_eq!(real.acts().len(), 1);
    let desk_acts = made.lock().map(|m| m[0].acts().len()).unwrap_or(0);
    assert_eq!(desk_acts, 2);
    // the first conversation still has the person's screen to itself
    assert!(!w.call(&w.mine, click()).await.is_error);
    assert_eq!(real.acts().len(), 2);
}

/// What the host knows of a hand: Linux with Xvfb (`own_desktop`) or without.
fn caps(with_xvfb: bool) -> String {
    let mut caps: serde_json::Value =
        serde_json::from_str(&anybot_machine::Caps::here(true, true, true).to_json())
            .unwrap_or_default();
    caps["os"] = json!("linux");
    let state = if with_xvfb { "ok" } else { "missing" };
    caps["needs"] = json!({"items": [{"id": "own_desktop", "state": state}], "manager": ""});
    caps.to_string()
}

// FR-scr-13, FR-thr-4
#[tokio::test]
async fn on_a_linux_hand_with_xvfb_the_second_conversation_is_sent_to_its_own_desktop_there() {
    let w = world("desk-hand", ScreenHold::default()).await;
    let db = &w.mine.db;
    let with = db
        .add_machine("a".into(), "k".into(), "f".into(), caps(true), "1".into())
        .await
        .unwrap_or(0);
    let without = db
        .add_machine(
            "b".into(),
            "k2".into(),
            "f2".into(),
            caps(false),
            "1".into(),
        )
        .await
        .unwrap_or(0);
    let hands = Arc::new(Hands::default());
    let held = Arc::new(HeldMachines::new(
        Shared(hands.clone()),
        &w.hold,
        &browser_of(&w),
    ));
    let run = |who: &anybot_tools::test_support::Setup, machine: i64| {
        let (ctx, _stop) = who.ctx("h1");
        let held = held.clone();
        async move { held.run(machine, "computer", click(), ctx).await }
    };
    assert!(!run(&w.mine, with).await.is_error);
    assert!(!run(&w.other, with).await.is_error);
    let desk_of = |i: usize| {
        hands
            .0
            .lock()
            .map(|h| h[i].2.get("desk").cloned())
            .ok()
            .flatten()
    };
    assert_eq!(desk_of(0), None);
    assert!(desk_of(1).is_some_and(|d| d.is_string()));
    // the Bot keeps going there once the screen is free
    w.hold.turn_ended(w.mine.bot, w.mine.thread);
    assert!(!run(&w.other, with).await.is_error);
    assert!(desk_of(2).is_some());
    // a hand without Xvfb: the second conversation waits in line
    assert!(!run(&w.mine, without).await.is_error);
    let waiting = {
        let (ctx, _stop) = w.other.ctx("h2");
        let held = held.clone();
        tokio::spawn(async move {
            let out = held.run(without, "computer", click(), ctx).await;
            drop(_stop);
            out
        })
    };
    let_it_wait().await;
    assert!(!waiting.is_finished());
    w.hold.turn_ended(w.mine.bot, w.mine.thread);
    let went = waiting.await.unwrap_or_else(|_| ToolOutput::error("lost"));
    assert!(!went.is_error);
    assert_eq!(desk_of(4), None);
}
