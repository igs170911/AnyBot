//! Tests of the memory that goes with the prompt: pinned notes in the system message, and the chunks found for a message kept as they were.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use anybot_provider::Role;
use anybot_tools::{BoxFuture, PromptContext, Toolbox};
use serde_json::json;

use crate::test_support::build_with;
use crate::test_support::lp::L;
use crate::test_support::scripted::{Probe, Reply, Scripted, all_text, results_in};

struct Fake {
    asked: AtomicUsize,
}

impl PromptContext for Fake {
    fn skills_index(&self, _bot: i64) -> BoxFuture<'_, String> {
        Box::pin(async { String::new() })
    }

    fn memory_pinned(&self, _bot: i64) -> BoxFuture<'_, String> {
        Box::pin(async { "〔關於你〕名字叫小明".to_owned() })
    }

    fn memory_for_message(&self, _bot: i64, _text: &str) -> BoxFuture<'_, String> {
        let n = self.asked.fetch_add(1, Ordering::SeqCst) + 1;
        Box::pin(async move { format!("〔舊事{n}〕內容{n}") })
    }
}

async fn rig(name: &str) -> (L, Arc<Fake>) {
    let gw = Scripted::new(|r| {
        let k = results_in(r);
        if k >= 1 {
            Reply::text("好")
        } else {
            Reply::calls(&[("c", "look", json!({}))])
        }
    });
    let fake = Arc::new(Fake {
        asked: AtomicUsize::new(0),
    });
    let mut tb = Toolbox::empty().with_gate(Arc::new(anybot_tools::test_support::AllowAll));
    tb.register(Probe::new("look", |_| anybot_tools::ToolOutput::ok("ok")));
    let (db, agent, bot, thread) = build_with(name, 1, gw.clone(), tb, fake.clone()).await;
    (
        L {
            db,
            agent,
            bot,
            thread,
            gw,
        },
        fake,
    )
}

// FR-mem-17, FR-mem-18, FR-mem-19, NFR-mem-7
#[tokio::test]
async fn pinned_memory_is_in_the_system_message_and_each_message_keeps_what_was_found_for_it() {
    let (l, fake) = rig("carry-fixed").await;
    l.say("c1", "我叫什麼").await;
    l.wait("turn.ended", 1).await;
    l.idle().await;
    l.say("c2", "再問一次").await;
    l.wait("turn.ended", 2).await;
    let steps = l.gw.steps();
    assert!(steps.len() >= 3, "two steps, then one more turn");
    for r in &steps {
        assert!(all_text(r, Role::System).contains("名字叫小明"));
    }
    let (first, second) = (&steps[0], &steps[1]);
    let memory_of = |r: &anybot_provider::Request| {
        all_text(r, Role::User)
            .lines()
            .filter(|l| l.contains("〔舊事"))
            .collect::<Vec<_>>()
            .join("|")
    };
    assert_eq!(
        memory_of(first),
        memory_of(second),
        "same text at every step of a turn"
    );
    let last = steps.last().unwrap();
    let text = all_text(last, Role::User);
    assert!(text.contains("〔舊事1〕") && text.contains("〔舊事2〕"));
    assert_eq!(
        fake.asked.load(Ordering::SeqCst),
        2,
        "once per message, never again"
    );
    assert_eq!(l.bodies("memory.carried").await.len(), 2);
}
