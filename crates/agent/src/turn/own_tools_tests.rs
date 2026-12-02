//! The Bot's own tools in a real turn (#283): the work notes outlive a
//! summary word for word.

use std::sync::Arc;

use anybot_provider::{Request, Role};
use serde_json::json;

use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Reply, all_text, is_aside, results_in};
use anybot_tools::Tool;

/// A built-in tool by name.
fn builtin(name: &str) -> Arc<dyn Tool> {
    anybot_tools::builtin_tools()
        .into_iter()
        .find(|t| t.name() == name)
        .unwrap()
}

/// The last message's text.
fn last(r: &Request) -> String {
    r.messages
        .last()
        .map(|m| m.text_joined())
        .unwrap_or_default()
}

const PLAN: &str = "- [x] 讀 config.toml\n- [ ] 把 port 改成 8080（使用者指定）";

fn noting(r: &Request) -> Reply {
    if is_aside(r) {
        return Reply::summary("目標：改設定");
    }
    if last(r).contains("改設定") && results_in(r) == 0 {
        return Reply::calls(&[("n1", "work_notes", json!({ "notes": PLAN }))]);
    }
    Reply::text("好")
}

async fn turn(l: &L, n: usize, text: &str) {
    l.say(&format!("c{n}"), text).await;
    l.wait("turn.ended", n).await;
    while l.agent.is_running(l.thread) {
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn the_work_notes_come_back_word_for_word_after_a_summary() {
    let l = lp("own-notes", vec![builtin("work_notes")], None, noting).await;
    l.set("bot.keep_messages", json!(2)).await;
    turn(&l, 1, "改設定").await;
    assert_eq!(l.bodies("work.notes").await[0]["text"], PLAN);
    turn(&l, 2, &"字".repeat(200)).await;
    turn(&l, 3, &"話".repeat(200)).await;
    l.agent.summarize_now(l.thread).await.unwrap();
    turn(&l, 4, "繼續").await;
    let sent = l.gw.steps().pop().unwrap();
    let said = all_text(&sent, Role::User);
    assert_eq!(results_in(&sent), 0, "the call itself was summarised away");
    assert!(said.contains("【整理時的現況】"), "{said}");
    assert!(said.contains(PLAN), "the notes word for word: {said}");
}
