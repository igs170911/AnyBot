//! Tests of the hand-over: pausing the Bot's steps while the person drives.

use std::sync::Arc;
use std::time::Duration;

use anybot_tools::ToolContext;
use anybot_tools::test_support::{AllowAll, setup};
use tokio::sync::watch;

use crate::pool::Browser;

async fn browser() -> (Browser, ToolContext, watch::Sender<bool>, i64) {
    let s = setup("input-taken", 0).await;
    let b = Browser::new(s.db.clone(), Arc::new(AllowAll));
    let (ctx, stop) = s.ctx("call");
    (b, ctx, stop, s.thread)
}

// FR-br-14
#[tokio::test]
async fn a_step_waits_while_the_person_drives_and_goes_on_when_it_is_handed_back() {
    let (b, ctx, _stop, thread) = browser().await;
    assert!(!b.is_taken(thread));
    b.wait_released(&ctx).await;
    b.set_taken(thread, true);
    assert!(b.is_taken(thread));
    let waiting = tokio::spawn({
        let (b, ctx) = (b.clone(), ctx.clone());
        async move { b.wait_released(&ctx).await }
    });
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(!waiting.is_finished(), "still the person's");
    b.set_taken(thread, false);
    tokio::time::timeout(Duration::from_secs(2), waiting)
        .await
        .expect("goes on after the hand-back")
        .expect("no panic");
}

// FR-br-14
#[tokio::test]
async fn pressing_stop_ends_the_wait() {
    let (b, ctx, stop, thread) = browser().await;
    b.set_taken(thread, true);
    let waiting = tokio::spawn({
        let (b, ctx) = (b.clone(), ctx.clone());
        async move { b.wait_released(&ctx).await }
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    stop.send(true).expect("send stop");
    tokio::time::timeout(Duration::from_secs(2), waiting)
        .await
        .expect("stop ends the wait")
        .expect("no panic");
}
