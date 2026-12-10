//! Property tests that drive whole turns (fake model, real store) for the fixed flow bugs (#689).

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use anybot_provider::{Part, Request};
use anybot_tools::Toolbox;
use proptest::prelude::*;
use serde_json::json;

use crate::SendMode;
use crate::test_support::build;
use crate::test_support::lp::L;
use crate::test_support::scripted::{Reply, Scripted, results_in};

static N: AtomicU32 = AtomicU32::new(0);

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap()
}

fn asking(r: &Request) -> Reply {
    if results_in(r) == 0 {
        let q = json!({ "question": "which?", "choices": ["a", "b"] });
        return Reply::calls(&[("q1", "ask_user", q)]);
    }
    Reply::text("ok")
}

async fn with_questions(name: &str) -> L {
    let gw = Scripted::new(asking);
    let mut tb = Toolbox::empty().with_gate(Arc::new(anybot_tools::test_support::AllowAll));
    let ask = tb.questions().tool();
    tb.register(ask);
    let (db, agent, bot, thread) = build(name, 1, gw.clone(), tb).await;
    L {
        db,
        agent,
        bot,
        thread,
        gw,
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]

    // bug: 7427469f
    #[test]
    fn whatever_the_person_writes_while_the_bot_asks_is_the_answer_not_a_queued_message(
        text in "[a-z測試機 ]{1,10}", now in any::<bool>(),
    ) {
        prop_assume!(!text.trim().is_empty());
        let rt = runtime();
        let n = N.fetch_add(1, Ordering::Relaxed);
        rt.block_on(async {
            let l = with_questions(&format!("bug-ask-{n}")).await;
            l.say("c1", "deploy").await;
            l.wait("loop.paused", 1).await;
            let mode = if now { SendMode::Now } else { SendMode::Queue };
            let out = l.agent.send(l.thread, "c2".into(), text.clone(), mode).await.unwrap();
            prop_assert!(!out.queued, "left in the queue");
            l.wait("turn.ended", 1).await;
            let ended = l.ended().await;
            prop_assert_eq!(ended["reason"].as_str(), Some("done"));
            let second = l.gw.steps().pop().unwrap();
            let got = second.messages.iter().flat_map(|m| &m.content).any(|p| {
                matches!(p, Part::ToolResult { content, .. } if content.contains(text.trim()))
            });
            prop_assert!(got, "the answer is the tool result");
            let left = crate::queue_of(&l.db.thread_interjections(l.thread).await.unwrap());
            prop_assert!(left.is_empty(), "nothing waits to run again");
            Ok(())
        })?;
    }
}
