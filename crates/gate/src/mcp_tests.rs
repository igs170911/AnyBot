//! How the gate treats the tools of MCP servers: a tool that only reads runs, any other asks first.

use std::time::Duration;

use anybot_tools::MCP_READ_ONLY;
use serde_json::json;
use tokio::sync::watch;

use super::*;
use anybot_tools::test_support::setup;

fn mcp_call(
    bot: i64,
    thread: i64,
    id: &str,
    tool: &str,
    category: Option<&str>,
) -> (GateCall, watch::Sender<bool>) {
    let (tx, stop) = watch::channel(false);
    let c = GateCall {
        bot_id: bot,
        thread_id: thread,
        turn_id: 1,
        step: 1,
        call_id: id.into(),
        tool: tool.into(),
        category: category.map(str::to_owned),
        args: json!({"q": 1}),
        stop,
    };
    (c, tx)
}

async fn card_open(g: &PermissionGate, id: &str) {
    for _ in 0..200 {
        if g.inner.pending.lock().unwrap().keys().any(|k| k.2 == id) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no card for {id}");
}

async fn gate_for(name: &str) -> (PermissionGate, anybot_tools::test_support::Setup) {
    let s = setup(name, 1).await;
    (PermissionGate::new(s.db.clone(), "/h/u".into()), s)
}

// an MCP tool that says it only reads needs no card
#[tokio::test]
async fn a_read_only_mcp_tool_runs_without_asking() {
    let (g, s) = gate_for("gate-mcp-read").await;
    let (c, _tx) = mcp_call(
        s.bot,
        s.thread,
        "c1",
        "mcp__fake__echo",
        Some(MCP_READ_ONLY),
    );
    assert!(matches!(g.check(&c).await, Verdict::Allow(_)));
    assert!(g.inner.pending.lock().unwrap().is_empty());
}

// any other MCP tool asks on first use, offers always-allow for server/tool, and then runs by the rule
#[tokio::test]
async fn any_other_mcp_tool_asks_and_always_allow_covers_the_next_call() {
    let (g, s) = gate_for("gate-mcp-run").await;
    let (c, _tx) = mcp_call(s.bot, s.thread, "c1", "mcp__fake__add_note", None);
    let g2 = g.clone();
    let waiting = tokio::spawn(async move { g2.check(&c).await });
    card_open(&g, "c1").await;
    let asked = crate::tests::asked(&s).await;
    assert_eq!(asked[0]["why"], "no_rule");
    assert_eq!(asked[0]["drafts"][0]["category"], "mcp");
    assert_eq!(asked[0]["drafts"][0]["target"], "fake/add_note");
    let edit = (
        "mcp".to_owned(),
        "call".to_owned(),
        "fake/add_note".to_owned(),
        "*".to_owned(),
    );
    assert!(
        g.answer(s.thread, 1, "c1", Choice::AllowAlways, &[edit])
            .unwrap()
    );
    assert!(matches!(waiting.await.unwrap(), Verdict::Allow(_)));
    let (c, _tx) = mcp_call(s.bot, s.thread, "c2", "mcp__fake__add_note", None);
    assert!(matches!(g.check(&c).await, Verdict::Allow(_)));
    assert_eq!(crate::tests::asked(&s).await.len(), 1);
}

// a rule that blocks still stops a read-only tool
#[tokio::test]
async fn a_block_rule_still_stops_a_read_only_mcp_tool() {
    let (g, s) = gate_for("gate-mcp-block").await;
    let new = anybot_store::NewGateRule {
        category: "mcp".into(),
        action: "call".into(),
        target: "fake/*".into(),
        machine: "*".into(),
        result: "block".into(),
        note: String::new(),
        enabled: true,
        hook: Default::default(),
    };
    s.db.gate_add_rule(s.bot, new).await.unwrap();
    let (c, _tx) = mcp_call(
        s.bot,
        s.thread,
        "c1",
        "mcp__fake__echo",
        Some(MCP_READ_ONLY),
    );
    assert!(matches!(g.check(&c).await, Verdict::Deny(_)));
}
