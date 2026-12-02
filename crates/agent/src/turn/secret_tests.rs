//! Every tool result passes the secret filter in the loop (FR-sec-11), not
//! only the tools that mask their own output.

use std::sync::Arc;

use serde_json::json;

use crate::test_support::build;
use crate::test_support::scripted::{Probe, Reply, Scripted, results_in};
use anybot_provider::Part;
use anybot_store::{FileSource, Kind, NewSecret, Vault};
use anybot_tools::{ToolOutput, Toolbox};

const CANARY: &str = "tok_canary_98765";

// FR-sec-11, NFR-act-6
#[tokio::test]
async fn a_secret_in_any_tool_result_is_masked_before_the_model_sees_it() {
    // a tool that does nothing about secrets: it hands back what it found
    let leaky = Probe::new("leaky", |_| {
        ToolOutput::ok(format!("found {CANARY} in a file")).with_detail(json!({ "raw": CANARY }))
    });
    let gw = Scripted::new(|r| {
        if results_in(r) == 0 {
            Reply::calls(&[("c1", "leaky", json!({}))])
        } else {
            Reply::text("好")
        }
    });
    let mut tb = Toolbox::empty().with_gate(Arc::new(anybot_tools::test_support::AllowAll));
    tb.register(leaky);
    // the master key sits in a folder of its own, never the real keyring
    let keys = anybot_tools::test_support::temp_db("loop-secret-keys");
    let vault = Vault::new(Arc::new(FileSource::new(keys.path().parent().unwrap())));
    let (db, agent, _bot, thread) =
        build("loop-secret", 1, gw.clone(), tb.with_vault(vault.clone())).await;
    let key = NewSecret {
        kind: Kind::CommandKey,
        name: "deploy".into(),
        env_name: Some("DEPLOY".into()),
        hint: String::new(),
        bots: Vec::new(),
        value: CANARY.into(),
    };
    vault.add_secret(&db, key).await.unwrap();
    agent
        .send(thread, "c1".into(), "找".into(), crate::SendMode::Queue)
        .await
        .unwrap();
    crate::test_support::wait_for(&db, thread, "turn.ended", 1).await;
    let steps = gw.steps();
    let last = steps[1].messages.last().unwrap();
    let Part::ToolResult { content, .. } = &last.content[0] else {
        panic!("no result");
    };
    assert!(
        !content.contains(CANARY) && content.contains("●●●"),
        "{content}"
    );
    let events = db.thread_history(thread).await.unwrap();
    assert!(events.iter().all(|e| !e.data.body.contains(CANARY)));
}
