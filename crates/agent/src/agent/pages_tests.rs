//! Tests of reading a thread in pages of messages.

use serde_json::json;

use crate::projection::Item;
use crate::test_support::{Setup, ev, setup};

/// `n` rounds of a question and a finished answer, written straight into the log.
async fn rounds(s: &Setup, n: i64) {
    for i in 1..=n {
        let q = ev(
            s.thread,
            None,
            "chat.user",
            &json!({ "text": format!("問{i}") }),
        );
        s.db.append(q).await.unwrap();
        for (kind, body) in [
            ("turn.started", json!({})),
            ("model.call", json!({})),
            ("text.done", json!({ "text": format!("答{i}") })),
            ("turn.ended", json!({ "reason": "done" })),
        ] {
            s.db.append(ev(s.thread, Some(i), kind, &body))
                .await
                .unwrap();
        }
    }
}

fn texts(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .map(|i| match i {
            Item::User { text, .. }
            | Item::Bot { text, .. }
            | Item::Notice { text, .. }
            | Item::Summary { text, .. } => text.clone(),
            Item::Margin { .. } => String::new(),
        })
        .collect()
}

// FR-chat-22
#[tokio::test]
async fn messages_page_counts_messages_not_events() {
    let s = setup("page-count", 1).await;
    rounds(&s, 30).await; // 60 messages, 150 events
    let page = s.agent.messages(s.thread, None, 50).await.unwrap();
    assert_eq!(page.items.len(), 50);
    assert!(page.has_more);
    assert_eq!(texts(&page.items)[0], "問6");
    assert_eq!(texts(&page.items)[49], "答30");
    // a short thread fits one page
    let small = setup("page-small", 1).await;
    rounds(&small, 2).await;
    let page = small.agent.messages(small.thread, None, 50).await.unwrap();
    assert_eq!(page.items.len(), 4);
    assert!(!page.has_more && page.next_before.is_none());
}

#[tokio::test]
async fn older_page_continues_without_gap() {
    let s = setup("page-older", 1).await;
    rounds(&s, 30).await;
    let newest = s.agent.messages(s.thread, None, 50).await.unwrap();
    let before = newest.next_before.unwrap();
    let older = s.agent.messages(s.thread, Some(before), 50).await.unwrap();
    assert_eq!(
        texts(&older.items),
        [
            "問1", "答1", "問2", "答2", "問3", "答3", "問4", "答4", "問5", "答5"
        ]
    );
    assert!(!older.has_more);
    // together they are the whole thread, each message once
    let mut seqs: Vec<u64> = older
        .items
        .iter()
        .chain(&newest.items)
        .map(Item::seq)
        .collect();
    let total = seqs.len();
    seqs.dedup();
    assert_eq!(total, 60);
    assert_eq!(seqs.len(), 60);
}

#[tokio::test]
async fn the_newest_page_carries_the_latest_work_notes() {
    let s = setup("page-notes", 1).await;
    rounds(&s, 30).await;
    let newest = s.agent.messages(s.thread, None, 50).await.unwrap();
    assert_eq!(newest.work_notes, None);
    for text in ["- [ ] 計畫目標：舊的", "- [ ] 計畫目標：官網改版"] {
        s.db.append(ev(s.thread, None, "work.notes", &json!({ "text": text })))
            .await
            .unwrap();
    }
    let newest = s.agent.messages(s.thread, None, 50).await.unwrap();
    assert_eq!(
        newest.work_notes.as_deref(),
        Some("- [ ] 計畫目標：官網改版")
    );
    let older = s
        .agent
        .messages(s.thread, newest.next_before, 50)
        .await
        .unwrap();
    assert_eq!(older.work_notes, None, "only the newest page has them");
}
