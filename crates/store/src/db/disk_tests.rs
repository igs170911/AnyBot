//! The full-disk state of the store, driven by the test hook (no real disk is filled).

use anybot_core::EVENTS;

use crate::Db;
use crate::NewEvent;
use crate::test_support::temp_dir;

fn note() -> NewEvent {
    NewEvent::new("chat.notice", "bot", "{\"text\":\"x\"}")
}

#[tokio::test]
async fn a_refused_write_sets_the_state_and_every_write_is_refused_until_the_retry_works() {
    let db = Db::open(&temp_dir("disk-full")).unwrap();
    let watch = db.watch_disk_full();
    db.append(note()).await.unwrap();
    assert!(!db.disk_full());
    assert!(db.probe_disk().await, "nothing to clear is fine");

    db.simulate_disk_full(true);
    let err = db.append(note()).await.unwrap_err();
    assert!(err.is_disk_full());
    assert!(db.disk_full());
    assert!(watch.has_changed().unwrap());
    // refused at once, without touching SQLite: even after space is back, until a probe works
    db.simulate_disk_full(false);
    assert!(db.append(note()).await.unwrap_err().is_disk_full());

    assert!(db.probe_disk().await);
    assert!(!db.disk_full());
    db.append(note()).await.unwrap();
    // the log keeps that it happened
    let seq = db.tail_seq().await.unwrap();
    let all = db.last_event_of(&["system.disk_full"]).await.unwrap();
    assert!(
        all.is_some_and(|e| e.seq < seq),
        "recorded when it recovered"
    );
    assert!(EVENTS.iter().any(|d| d.kind == "system.disk_full"));
}

#[tokio::test]
async fn a_probe_that_still_fails_keeps_the_state() {
    let db = Db::open(&temp_dir("disk-full-probe")).unwrap();
    db.simulate_disk_full(true);
    let _ = db.append(note()).await;
    assert!(!db.probe_disk().await);
    assert!(db.disk_full());
}

#[test]
fn the_errors_of_a_full_disk_are_told_apart_from_others() {
    use crate::Error;
    let full =
        rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL), None);
    assert!(Error::Sqlite(full).is_disk_full());
    let io = std::io::Error::from(std::io::ErrorKind::StorageFull);
    assert!(Error::io("x", io).is_disk_full());
    assert!(!Error::WriterGone.is_disk_full());
    assert!(!Error::Sqlite(rusqlite::Error::QueryReturnedNoRows).is_disk_full());
}
