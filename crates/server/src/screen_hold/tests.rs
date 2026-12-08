//! Taking and freeing the screen of a machine.

use std::time::Duration;

use anybot_tools::Curator;

use super::{Pass, ScreenHold};

// FR-scr-13
#[test]
fn a_screen_has_one_conversation_at_a_time_and_a_turn_end_frees_it() {
    let hold = ScreenHold::default();
    assert_eq!(hold.claim(1, 10, 100), Ok(()));
    assert_eq!(hold.claim(1, 10, 100), Ok(()));
    assert_eq!(hold.claim(1, 11, 101), Err(10));
    // another machine is another screen
    assert_eq!(hold.claim(2, 11, 101), Ok(()));
    hold.turn_ended(10, 100);
    assert_eq!(hold.claim(1, 11, 101), Ok(()));
    assert_eq!(hold.claim(1, 10, 100), Err(11));
}

// FR-scr-13
#[test]
fn a_quiet_conversation_loses_the_screen_after_the_lease() {
    let hold = ScreenHold::default().with_lease(Duration::ZERO);
    assert_eq!(hold.claim(1, 10, 100), Ok(()));
    assert_eq!(hold.claim(1, 11, 101), Ok(()));
}

fn click() -> serde_json::Value {
    serde_json::json!({"action": "click", "name": "Ready"})
}

/// A conversation of another Bot holds machine 1 of `hold`.
fn held_by_another(hold: &ScreenHold, me: &anybot_tools::test_support::Setup) {
    assert_eq!(hold.claim(1, me.bot + 100, me.thread + 100), Ok(()));
}

// FR-scr-13
#[tokio::test]
async fn waiting_in_line_shows_whom_it_waits_for_and_goes_when_the_lease_runs_out() {
    let me = anybot_tools::test_support::setup("hold-queue-lease", 0).await;
    let hold = ScreenHold::default().with_lease(Duration::from_millis(300));
    held_by_another(&hold, &me);
    let before = me.db.tail_seq().await.unwrap_or(0);
    let (ctx, _stop) = me.ctx("q1");
    let act = click();
    let pass = tokio::time::timeout(Duration::from_secs(5), hold.pass(1, &act, &ctx, false));
    assert!(matches!(pass.await, Ok(Pass::Go)));
    let events = me.db.read_since(before, 10).await.unwrap_or_default();
    let shown: Vec<&str> = events
        .iter()
        .filter(|e| e.data.kind == "tool.progress")
        .map(|e| e.data.body.as_str())
        .collect();
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert!(shown[0].contains("screen_queue"), "{shown:?}");
    // and now this conversation is the one that has it
    assert_eq!(hold.holder(1).map(|(_, t)| t), Some(me.thread));
}

// FR-scr-13
#[tokio::test]
async fn the_stop_button_ends_the_wait_in_line() {
    let me = anybot_tools::test_support::setup("hold-queue-stop", 0).await;
    let hold = ScreenHold::default();
    held_by_another(&hold, &me);
    let (ctx, stop) = me.ctx("q2");
    let act = click();
    let waiting = hold.pass(1, &act, &ctx, false);
    let _ = stop.send(true);
    match tokio::time::timeout(Duration::from_secs(5), waiting).await {
        Ok(Pass::Refused(why)) => assert!(why.contains("排隊"), "{why}"),
        _ => panic!("the wait did not end with a refusal"),
    }
}

// FR-scr-13
#[tokio::test]
async fn a_wait_in_line_that_is_too_long_gives_up_and_says_so() {
    let me = anybot_tools::test_support::setup("hold-queue-max", 0).await;
    let hold = ScreenHold::default().with_wait_max(Duration::from_millis(150));
    held_by_another(&hold, &me);
    let (ctx, _stop) = me.ctx("q3");
    match tokio::time::timeout(Duration::from_secs(5), hold.pass(1, &click(), &ctx, false)).await {
        Ok(Pass::Refused(why)) => assert!(why.contains("排隊等了"), "{why}"),
        _ => panic!("the wait did not give up"),
    }
}

// FR-scr-13
#[tokio::test]
async fn looking_never_waits_and_going_elsewhere_is_told_who_has_it() {
    let me = anybot_tools::test_support::setup("hold-queue-look", 0).await;
    let hold = ScreenHold::default();
    held_by_another(&hold, &me);
    let (ctx, _stop) = me.ctx("q4");
    let look = serde_json::json!({"action": "zoom"});
    assert!(matches!(hold.pass(1, &look, &ctx, false).await, Pass::Go));
    assert!(matches!(
        hold.pass(1, &click(), &ctx, true).await,
        Pass::Busy(b) if b == me.bot + 100
    ));
}
