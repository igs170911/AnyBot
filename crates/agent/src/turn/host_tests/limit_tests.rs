//! Finishing the last allowed step of an external agent must not show the step-limit card.

use std::sync::Arc;
use std::time::Duration;

use serde_json::json;

use crate::test_support::lp::lp;
use crate::test_support::scripted::{Ask, Reply};
use anybot_tools::{BoxFuture, Gate, GateCall, Permit, Verdict};

struct AllowAll;

impl Gate for AllowAll {
    fn check<'a>(&'a self, _: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async { Verdict::Allow(Permit::unchecked()) })
    }
}

// FR-loop-19
#[tokio::test]
async fn settling_the_last_allowed_step_does_not_pause_at_the_step_limit() {
    let asks = vec![Ask::Settled("shell", json!({ "command": "ls" }), true)];
    let l = lp(
        "host-settled-at-limit",
        vec![],
        Some(Arc::new(AllowAll)),
        move |_| Reply::text("agent done").asking(asks.clone()),
    )
    .await;
    // step 1 is the model call, step 2 is the permission; the settled report is not a third step
    l.set("bot.max_steps", json!(2)).await;
    l.say("c1", "go").await;
    let ended = tokio::time::timeout(Duration::from_secs(3), l.wait("turn.ended", 1)).await;
    assert!(
        ended.is_ok(),
        "settled at the limit paused instead of finishing: {:?}",
        l.bodies("loop.paused").await
    );
    assert_eq!(l.ended().await["reason"], "done");
    assert!(l.bodies("loop.paused").await.is_empty());
}
