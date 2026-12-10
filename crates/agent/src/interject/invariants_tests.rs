//! State-machine test of the turn invariants (docs/INVARIANTS.md, INV-turn-*): random
//! messages, queued or sent at once, at random moments, into the real agent on a scripted model.

use std::time::Duration;

use proptest::prelude::*;
use serde_json::Value;

use crate::SendMode;
use crate::test_support::{Step, setup, wait_idle};

fn text_of(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v["text"].as_str().map(str::to_owned))
        .unwrap_or_default()
}

proptest! {
    // INV-turn-1 (queue part), INV-turn-2, INV-turn-3
    #[test]
    fn messages_in_any_mix_never_overlap_turns_and_are_never_lost(
        sends in prop::collection::vec((any::<bool>(), 0u64..15), 1..5),
    ) {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()
            .map_err(|e| TestCaseError::fail(e.to_string()))?;
        rt.block_on(async {
            let s = setup("inv-turns", 1).await;
            s.fake.script(1, vec![Step::Text("ok"), Step::Wait(Duration::from_millis(8)), Step::Done]);
            let mut texts = Vec::new();
            for (n, (now, gap)) in sends.iter().enumerate() {
                let text = format!("m{n}");
                let mode = if *now { SendMode::Now } else { SendMode::Queue };
                s.agent.send(s.thread, format!("c{n}"), text.clone(), mode).await
                    .map_err(|e| TestCaseError::fail(e.to_string()))?;
                texts.push(text);
                tokio::time::sleep(Duration::from_millis(*gap)).await;
            }
            wait_idle(&s).await;
            let events = s.db.thread_history(s.thread).await.map_err(|e| TestCaseError::fail(e.to_string()))?;
            // INV-turn-2: a thread has at most one turn open, and every turn that began ends
            let mut open: Option<i64> = None;
            for e in &events {
                match e.data.kind.as_str() {
                    "turn.started" => {
                        prop_assert_eq!(open, None, "a turn began while another was open");
                        open = e.data.turn_id;
                    }
                    "turn.ended" => {
                        prop_assert_eq!(open, e.data.turn_id);
                        open = None;
                    }
                    _ => {}
                }
            }
            prop_assert_eq!(open, None, "a turn never ended");
            // INV-turn-3: every message sent is in the conversation once (read by a turn), none lost
            let read: Vec<String> = events.iter().filter(|e| e.data.kind == "chat.user").map(|e| text_of(&e.data.body)).collect();
            let mut sorted = read.clone();
            sorted.sort();
            let mut want = texts.clone();
            want.sort();
            prop_assert_eq!(sorted, want);
            // INV-turn-1: and nothing is left waiting in the queue
            let page = s.agent.messages(s.thread, None, 100).await.map_err(|e| TestCaseError::fail(e.to_string()))?;
            prop_assert!(page.queue.is_empty());
            Ok(())
        })?;
    }
}
