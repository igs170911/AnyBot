//! `/review` (INV-review-1): only calls that look or mark, fresh eyes, and only in a project.

use std::sync::Arc;

use anybot_provider::Role;
use anybot_tools::{Tool, Toolbox};
use serde_json::json;

use crate::test_support::build;
use crate::test_support::lp::L;
use crate::test_support::scripted::{Probe, Reply, Scripted, all_text, results_in};

/// A Bot that edits when it may and reads the changes when it is asked to review.
async fn bot(name: &str, project: bool) -> L {
    let gw = Scripted::new(|r| {
        if !all_text(r, Role::User).contains("/review") {
            return Reply::text("第一次的回答");
        }
        match results_in(r) {
            0 => Reply::calls(&[("c1", "edit_file", json!({ "path": "a" }))]),
            1 => Reply::calls(&[("c2", "read_changes", json!({}))]),
            _ => Reply::text("沒找到"),
        }
    });
    let read: Arc<dyn Tool> = Probe::ok("read_changes");
    let gate = Arc::new(anybot_tools::test_support::AllowAll);
    let mut tools = Toolbox::empty().with_gate(gate).with_review(vec![read]);
    tools.register(Probe::ok("edit_file"));
    tools.register(Probe::ok("read_file"));
    let (db, agent, bot, mut thread) = build(name, 1, gw.clone(), tools).await;
    if project {
        let dir = anybot_store::scratch::path("agent-tests", name);
        std::fs::create_dir_all(&dir).unwrap();
        let dir = std::fs::canonicalize(dir).unwrap().display().to_string();
        thread = db
            .create_project_thread(bot, dir)
            .await
            .unwrap()
            .unwrap()
            .id;
    }
    let l = L {
        db,
        agent,
        bot,
        thread,
        gw,
    };
    l.say("m1", "金額要含稅").await;
    l.wait("turn.ended", 1).await;
    l.say("m2", "/review 金額").await;
    l.wait("turn.ended", 2).await;
    l
}

// INV-review-1
#[tokio::test]
async fn it_only_looks_and_starts_without_the_talk_before() {
    let l = bot("review-turn", true).await;
    let done = l.bodies("tool.finished").await;
    let of = |name: &str| done.iter().find(|b| b["name"] == name).unwrap()["outcome"].clone();
    assert_ne!(of("edit_file"), "done");
    assert_eq!(of("read_changes"), "done");
    assert_eq!(l.bodies("review.started").await.len(), 1);
    let asked = l.gw.requests();
    let review = asked
        .iter()
        .find(|r| all_text(r, Role::User).contains("/review"));
    let review = review.unwrap();
    // what the person wanted is told, what the Bot said is not
    assert!(all_text(review, Role::User).contains("金額要含稅"));
    assert!(!format!("{:?}", review.messages).contains("第一次的回答"));
    let names: Vec<&str> = review.tools.iter().map(|t| t.name.as_str()).collect();
    assert!(names.contains(&"read_changes") && names.contains(&"read_file"));
    assert!(!names.contains(&"edit_file"));

    // the conversation goes on with all of it, and with its own tools
    l.say("m3", "好").await;
    l.wait("turn.ended", 3).await;
    let last = l.gw.requests().pop().unwrap();
    assert!(format!("{:?}", last.messages).contains("第一次的回答"));
    assert!(last.tools.iter().all(|t| t.name != "read_changes"));
}

// INV-review-1
#[tokio::test]
async fn outside_a_project_it_is_a_plain_message() {
    let l = bot("review-none", false).await;
    assert!(l.bodies("review.started").await.is_empty());
    let last = l.gw.requests().pop().unwrap();
    assert!(last.tools.iter().all(|t| t.name != "read_changes"));
}
