//! Tests of a hand's background command events in the host's log.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use anybot_tools::test_support::{AcceptAll, setup};
use proptest::prelude::*;
use serde_json::{Value, json};

use super::{deliver, parse_thread};
use crate::{Hub, Timing};

#[test]
fn parse_thread_reads_bot_and_thread_ids() {
    assert_eq!(parse_thread("12:34"), Some((12, 34)));
    assert_eq!(parse_thread("bad"), None);
    assert_eq!(parse_thread("12:x"), None);
}

static N: AtomicU32 = AtomicU32::new(0);

/// The hand's log: command `i` starts, and ends if `ends[i]` says so, `gap` other events in between.
fn hand_log(ends: &[bool], gap: u64) -> Vec<(u64, Value)> {
    let mut seq = 0;
    let mut log = Vec::new();
    for (i, end) in ends.iter().enumerate() {
        seq += gap;
        let started = seq;
        let body = json!({ "id": i, "command": "render.sh", "interactive": false });
        log.push((
            seq,
            json!({ "kind": "job.started", "hand_seq": seq, "body": body }),
        ));
        if *end {
            seq += gap;
            let body = json!({ "id": i, "command": "render.sh", "exit": 0, "secs": 1, "by": null, "started_seq": started });
            log.push((
                seq,
                json!({ "kind": "job.ended", "hand_seq": seq, "body": body }),
            ));
        }
    }
    log
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    // INV-job-2
    #[test]
    fn however_often_the_line_drops_each_event_is_written_once_and_each_end_finds_its_start(
        ends in proptest::collection::vec(any::<bool>(), 1..6),
        gap in 1u64..4,
        // each connection begins at an event the host said it has, and drops after some more; the host may restart
        lines in proptest::collection::vec((0usize..100, 0usize..100, any::<bool>()), 0..6),
    ) {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let k = N.fetch_add(1, Ordering::Relaxed);
        rt.block_on(async {
            let s = setup(&format!("machine-hub-jobs{k}"), 0).await;
            let id = format!("{}:{}", s.bot, s.thread);
            let new_hub = || Hub::new(s.db.clone(), Arc::new(AcceptAll), Timing::default());
            let mut hub = new_hub();
            let log = hand_log(&ends, gap);
            let mut had = 0;
            for (from, upto, restart) in lines.into_iter().chain([(0, 100, true)]) {
                let from = (had + 1) * from / 100;
                let upto = from + (log.len() - from) * upto / 100;
                for (seq, event) in &log[from..upto] {
                    let seen = deliver(&hub.inner, 2, &id, &event.to_string()).await;
                    prop_assert_eq!(seen, Some(*seq));
                }
                had = had.max(upto);
                if restart {
                    hub = new_hub();
                }
            }
            let read = |kind| s.db.thread_events_of_kind(s.thread, kind, 0, u64::MAX);
            let starts = read("job.started").await.unwrap();
            let written = read("job.ended").await.unwrap();
            prop_assert_eq!(starts.len(), ends.len());
            prop_assert_eq!(written.len(), ends.iter().filter(|e| **e).count());
            for e in &written {
                let b: Value = serde_json::from_str(&e.data.body).unwrap();
                let start = starts.iter().find(|s| Some(s.seq) == b["started_seq"].as_u64()).unwrap();
                let of: Value = serde_json::from_str(&start.data.body).unwrap();
                prop_assert_eq!(&of["id"], &b["id"]);
            }
            Ok(())
        })?;
    }
}

// INV-job-2
#[tokio::test]
async fn an_end_with_no_known_start_never_keeps_the_seq_of_the_hands_log() {
    let s = setup("machine-hub-jobs-lost", 0).await;
    let hub = Hub::new(s.db.clone(), Arc::new(AcceptAll), Timing::default());
    let id = format!("{}:{}", s.bot, s.thread);
    for (seq, by) in [(7, Value::Null), (8, json!("restart"))] {
        let body =
            json!({ "id": 1, "command": "x", "exit": 0, "secs": 1, "by": by, "started_seq": 3 });
        let event = json!({ "kind": "job.ended", "hand_seq": seq, "body": body });
        assert_eq!(
            deliver(&hub.inner, 2, &id, &event.to_string()).await,
            Some(seq)
        );
    }
    let got =
        s.db.thread_events_of_kind(s.thread, "job.ended", 0, u64::MAX)
            .await
            .unwrap();
    assert_eq!(
        got.len(),
        1,
        "one that was lost unheard of has nothing to tell"
    );
    let b: Value = serde_json::from_str(&got[0].data.body).unwrap();
    assert_eq!(b["started_seq"], Value::Null);
}

// INV-job-2: what the host can do nothing with is taken off the hand's hands, so it is not sent for ever
#[tokio::test]
async fn an_event_that_says_nothing_is_not_sent_again() {
    let db = setup("machine-hub-jobs-odd", 0).await.db;
    let hub = Hub::new(db, Arc::new(AcceptAll), Timing::default());
    let say = |kind: &str| json!({ "kind": kind, "hand_seq": 9, "body": {} }).to_string();
    for (id, data, want) in [
        ("1:1", say("tool.progress"), Some(9)),
        ("nobody", say("job.started"), Some(9)),
        (
            "1:1",
            json!({ "kind": "job.started", "hand_seq": 9 }).to_string(),
            Some(9),
        ),
        ("1:1", "not json".to_owned(), None),
    ] {
        assert_eq!(deliver(&hub.inner, 2, id, &data).await, want, "{data}");
    }
}
