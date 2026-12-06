//! Tests of appending and reading events.

use crate::Db;
use crate::test_support::temp_dir;

fn ev(n: usize) -> crate::NewEvent {
    crate::NewEvent::new("test", "user", format!("{{\"text\":\"{n}\"}}"))
}

// NFR-chat-9, FR-act-1
#[tokio::test]
async fn events_are_ordered_by_seq() {
    let db = Db::open(&temp_dir("ordered")).unwrap();
    let mut seqs = Vec::new();
    for n in 0..20 {
        seqs.push(db.append(ev(n)).await.unwrap());
    }
    assert!(seqs.windows(2).all(|w| w[0] < w[1]));
    let got = db.read_since(0, 100).await.unwrap();
    assert_eq!(got.iter().map(|e| e.seq).collect::<Vec<_>>(), seqs);
    assert_eq!(got[3].data.body, "{\"text\":\"3\"}");
    assert_eq!(got[3].data.v, 1);
    assert_eq!(db.read_since(0, 5).await.unwrap().len(), 5);
}

#[tokio::test]
async fn read_since_returns_only_newer() {
    let db = Db::open(&temp_dir("since")).unwrap();
    let mut seqs = Vec::new();
    for n in 0..5 {
        seqs.push(db.append(ev(n)).await.unwrap());
    }
    let got = db.read_since(seqs[1], 100).await.unwrap();
    assert_eq!(got.iter().map(|e| e.seq).collect::<Vec<_>>(), seqs[2..]);
    assert!(db.read_since(seqs[4], 100).await.unwrap().is_empty());
}

// FR-chat-11
#[tokio::test]
async fn append_with_same_client_id_stores_once() {
    let db = Db::open(&temp_dir("dedup")).unwrap();
    let mut e = ev(1);
    e.client_id = Some("c-1".into());
    e.thread_id = Some(7);
    let first = db.append(e.clone()).await.unwrap();
    let again = db.append(e).await.unwrap();
    assert_eq!(first, again);
    let other = db.append(ev(2)).await.unwrap();
    assert!(other > first);
    let got = db.read_since(0, 100).await.unwrap();
    assert_eq!(got.len(), 2);
    assert_eq!(got[0].data.thread_id, Some(7));
    assert_eq!(got[0].data.client_id.as_deref(), Some("c-1"));
}

// NFR-sys-9
#[tokio::test]
async fn broadcast_happens_after_commit() {
    let db = Db::open(&temp_dir("broadcast")).unwrap();
    let mut rx = db.subscribe();
    let writer = {
        let db = db.clone();
        tokio::spawn(async move {
            for n in 0..50 {
                db.append(ev(n)).await.unwrap();
            }
        })
    };
    for _ in 0..50 {
        let seq = rx.recv().await.unwrap();
        let got = db.read_since(seq - 1, 1).await.unwrap();
        assert_eq!(
            got.first().map(|e| e.seq),
            Some(seq),
            "seq {seq} not visible yet"
        );
    }
    writer.await.unwrap();
    // A de-duplicated append announces nothing.
    let mut e = ev(99);
    e.client_id = Some("same".into());
    let seq = db.append(e.clone()).await.unwrap();
    assert_eq!(rx.recv().await.unwrap(), seq);
    db.append(e).await.unwrap();
    assert!(rx.try_recv().is_err());
}

#[tokio::test]
#[ignore = "perf: run with `make perf`"]
async fn append_is_under_1ms() {
    let db = Db::open(&temp_dir("perf")).unwrap();
    let mut times = Vec::new();
    for n in 0..1000 {
        let start = std::time::Instant::now();
        db.append(ev(n)).await.unwrap();
        times.push(start.elapsed());
    }
    times.sort_unstable();
    let median = times[times.len() / 2];
    println!("append median: {median:?}");
    assert!(
        median < std::time::Duration::from_millis(1),
        "median {median:?}"
    );
}

// NFR-act-7
#[tokio::test]
async fn an_unregistered_kind_or_field_is_refused() {
    let db = Db::open(&temp_dir("unregistered")).unwrap();
    let e = crate::NewEvent::new("made.up", "user", "{}");
    assert!(matches!(db.append(e).await, Err(crate::Error::Event(_))));
    let e = crate::NewEvent::new("test", "user", "{\"text\":\"a\",\"other\":1}");
    assert!(matches!(db.append(e).await, Err(crate::Error::Event(_))));
    assert_eq!(db.tail_seq().await.unwrap(), 0);
}

#[test]
fn the_version_comes_from_the_registry() {
    let e = crate::NewEvent::new("tool.call", "bot", "{}");
    assert_eq!(e.v, anybot_core::event_def("tool.call").unwrap().version);
}

#[tokio::test]
async fn the_newest_event_of_some_kinds() {
    let db = Db::open(&temp_dir("last-of")).unwrap();
    assert!(
        db.last_event_of(&["backup.done", "backup.failed"])
            .await
            .unwrap()
            .is_none()
    );
    for kind in ["backup.done", "test", "backup.failed", "test"] {
        db.append(crate::NewEvent::new(kind, "user", "{}".to_owned()))
            .await
            .unwrap();
    }
    let got = db
        .last_event_of(&["backup.done", "backup.failed"])
        .await
        .unwrap()
        .unwrap();
    assert_eq!(got.data.kind, "backup.failed");
    assert_eq!(
        db.last_event_of(&["backup.done"])
            .await
            .unwrap()
            .unwrap()
            .data
            .kind,
        "backup.done"
    );
}
