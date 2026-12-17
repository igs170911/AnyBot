//! An agent's own bookkeeping tool (marked `own` by the provider) made
//! without asking does not stop the agent; an unknown one still does.

use std::sync::Arc;

use anybot_tools::{BoxFuture, Gate, GateCall, Permit, Verdict};

use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Ask, Reply};

struct Asks;

impl Gate for Asks {
    fn check<'a>(&'a self, _c: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async { Verdict::Allow(Permit::unchecked()) })
    }
    fn would_allow<'a>(&'a self, _c: &'a GateCall) -> BoxFuture<'a, bool> {
        Box::pin(async { false })
    }
}

fn log(l: &L) -> Vec<String> {
    l.gw.host_log.lock().unwrap().clone()
}

#[tokio::test]
async fn an_unasked_tool_search_goes_on_but_an_unknown_tool_stops_the_agent() {
    let asks = vec![Ask::ActedOwn("acp_other"), Ask::Acted("acp_other")];
    let l = lp("host-internal", vec![], Some(Arc::new(Asks)), move |_| {
        Reply::text("agent done").asking(asks.clone())
    })
    .await;
    l.say("c1", "go").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(log(&l), ["acted:Go", "acted:Guard"]);
}
