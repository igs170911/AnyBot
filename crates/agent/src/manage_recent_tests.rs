//! Tests for reading only the part of a thread its prompt is built from.
use anybot_store::NewEvent;
use serde_json::json;

use crate::SendMode;
use crate::test_support::{setup, wait_for};

async fn talk(s: &crate::test_support::Setup, cid: &str, text: &str) {
    let ended = |s: &crate::test_support::Setup| {
        let (db, t) = (s.db.clone(), s.thread);
        async move {
            db.thread_events_of_kind(t, "turn.ended", 0, u64::MAX)
                .await
                .unwrap()
                .len()
        }
    };
    let before = ended(s).await;
    s.agent
        .send(s.thread, cid.into(), text.into(), SendMode::Queue)
        .await
        .unwrap();
    wait_for(&s.db, s.thread, "turn.ended", before + 1).await;
    for _ in 0..400 {
        if !s.agent.is_running(s.thread) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    unreachable!("the thread stays busy");
}

// A long thread is not read whole at every step: only what the newest summary keeps.
#[tokio::test]
async fn after_a_summary_only_what_it_keeps_is_read_and_the_prompt_is_the_same() {
    let s = setup("mg-recent", 3).await;
    talk(&s, "c1", "第一個問題").await;
    talk(&s, "c2", "第二個問題").await;
    let thread = s.agent.thread(s.thread).await.unwrap();
    // never summarized: everything is read
    let all = s.agent.prompt_history(&thread).await.unwrap();
    assert_eq!(
        s.agent.prompt_recent(&thread).await.unwrap().len(),
        all.len()
    );
    let second = all
        .iter()
        .rfind(|e| e.data.kind == "chat.user")
        .unwrap()
        .seq;
    let mut e = NewEvent::new(
        "context.summary",
        "bot",
        json!({ "text": "摘要", "keep_from_seq": second }).to_string(),
    );
    e.thread_id = Some(s.thread);
    e.bot_id = Some(thread.bot_id);
    s.db.append(e).await.unwrap();
    talk(&s, "c3", "第三個問題").await;
    let all = s.agent.prompt_history(&thread).await.unwrap();
    let recent = s.agent.prompt_recent(&thread).await.unwrap();
    assert!(recent.len() < all.len());
    let kept: Vec<u64> = all
        .iter()
        .filter(|e| e.seq >= second)
        .map(|e| e.seq)
        .collect();
    assert_eq!(recent.iter().map(|e| e.seq).collect::<Vec<_>>(), kept);
    // the builder skips what the summary replaced, so both make the same messages
    let build = |events: &[anybot_store::Event]| {
        format!("{:?}", crate::prompt::build_messages("x", events))
    };
    assert_eq!(build(&recent), build(&all));
}
