//! Tests of the writer thread and the pool of read-only connections.

use rusqlite::Connection;

use super::{MAX_IDLE, Readers, Writer};
use crate::error::Error;
use crate::test_support::temp_dir;

fn writer() -> Writer {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch("CREATE TABLE log (n INTEGER)").unwrap();
    Writer::start(conn).unwrap()
}

#[tokio::test]
async fn jobs_run_one_after_another_on_one_connection() {
    let w = writer();
    for n in 0..5_i64 {
        w.run(move |c| {
            c.execute("INSERT INTO log (n) VALUES (?1)", [n])?;
            Ok(())
        })
        .await
        .unwrap();
    }
    let seen: Vec<i64> = w
        .run(|c| {
            let mut st = c.prepare("SELECT n FROM log ORDER BY rowid")?;
            let rows = st.query_map([], |r| r.get(0))?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
        .unwrap();
    assert_eq!(seen, [0, 1, 2, 3, 4]);
}

#[tokio::test]
async fn an_error_of_the_job_comes_back_and_the_writer_lives_on() {
    let w = writer();
    let bad = w
        .run(|c| Ok(c.execute("INSERT INTO nope VALUES (1)", [])?))
        .await;
    assert!(matches!(bad, Err(Error::Sqlite(_))));
    let n = w.run(|_| Ok(7)).await.unwrap();
    assert_eq!(n, 7);
}

#[tokio::test]
async fn a_dead_writer_thread_is_reported_not_hung_on() {
    let w = writer();
    // A job that panics ends the thread; its caller hears about it.
    let first: Result<(), Error> = w.run(|_| panic!("job blew up")).await;
    assert!(matches!(first, Err(Error::WriterGone)));
    // Later jobs cannot even be queued.
    let later = w.run(|_| Ok(1)).await;
    assert!(matches!(later, Err(Error::WriterGone)));
}

#[test]
fn a_reader_cannot_write() {
    let dir = temp_dir("readers-readonly");
    let path = dir.join("r.db");
    Connection::open(&path)
        .unwrap()
        .execute_batch("CREATE TABLE t (x INTEGER)")
        .unwrap();
    let readers = Readers::new(path);
    let out = readers.with(|c| Ok(c.execute("INSERT INTO t VALUES (1)", [])?));
    assert!(matches!(out, Err(Error::Sqlite(_))));
}

#[test]
fn opening_a_missing_database_fails_with_a_sqlite_error() {
    let dir = temp_dir("readers-missing");
    let readers = Readers::new(dir.join("absent.db"));
    let out = readers.with(|_| Ok(()));
    assert!(matches!(out, Err(Error::Sqlite(_))));
}

#[test]
fn a_connection_is_reused_after_it_is_handed_back() {
    let dir = temp_dir("readers-reuse");
    let path = dir.join("r.db");
    Connection::open(&path).unwrap();
    let readers = Readers::new(path);
    // A temp table lives and dies with its connection, so seeing it again
    // proves the second call got the same one.
    readers
        .with(|c| Ok(c.execute_batch("CREATE TEMP TABLE mark (x INTEGER)")?))
        .unwrap();
    let seen: i64 = readers
        .with(|c| {
            Ok(c.query_row(
                "SELECT count(*) FROM sqlite_temp_master WHERE name = 'mark'",
                [],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(seen, 1);
}

fn nested(readers: &Readers, depth: usize) {
    if depth > 0 {
        readers
            .with(|_| {
                nested(readers, depth - 1);
                Ok(())
            })
            .unwrap();
    }
}

#[test]
fn only_a_few_idle_connections_are_kept() {
    let dir = temp_dir("readers-cap");
    let path = dir.join("r.db");
    Connection::open(&path).unwrap();
    let readers = Readers::new(path);
    nested(&readers, MAX_IDLE + 3);
    assert_eq!(readers.idle.lock().unwrap().len(), MAX_IDLE);
}

// A restore swaps the database file and its log right after the old `Db` is dropped: an old
// writer still closing then broke the new file ("disk I/O error" in a restore property test).
#[test]
fn dropping_the_writer_waits_until_the_work_sent_is_done() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    let w = writer();
    let done = Arc::new(AtomicBool::new(false));
    let d = done.clone();
    let job: super::Job = Box::new(move |_| {
        std::thread::sleep(std::time::Duration::from_millis(300));
        d.store(true, Ordering::SeqCst);
    });
    w.tx.as_ref().unwrap().send(job).unwrap();
    drop(w);
    assert!(done.load(Ordering::SeqCst));
}

#[test]
fn the_writer_dropped_on_its_own_thread_does_not_wait_for_itself() {
    use std::sync::{Arc, Mutex};
    let slot = Arc::new(Mutex::new(Some(writer())));
    let tx = slot.lock().unwrap().as_ref().unwrap().tx.clone().unwrap();
    let (said, heard) = std::sync::mpsc::channel();
    let s = slot.clone();
    let job: super::Job = Box::new(move |_| {
        drop(s.lock().unwrap().take());
        said.send(()).unwrap();
    });
    tx.send(job).unwrap();
    drop(tx);
    heard
        .recv_timeout(std::time::Duration::from_secs(10))
        .unwrap();
    assert!(slot.lock().unwrap().is_none());
}

// INV-db-1: the file gets shorter under readers that have it mapped: each still reads one
// whole state of it, and none of them is ended by a page that is no longer there.
#[test]
fn readers_go_on_while_the_file_shrinks_under_them() {
    let dir = temp_dir("readers-shrink");
    let db = crate::Db::open(&dir).unwrap();
    let mut conn = Connection::open(db.path()).unwrap();
    conn.busy_timeout(std::time::Duration::from_secs(20))
        .unwrap();
    conn.execute_batch(
        "CREATE TABLE fat (n INTEGER PRIMARY KEY, x TEXT);
         CREATE TABLE left_over (n INTEGER); INSERT INTO left_over VALUES (0);",
    )
    .unwrap();
    let readers = std::sync::Arc::new(Readers::new(db.path().to_path_buf()));
    let mapped: i64 = readers
        .with(|c| Ok(c.query_row("PRAGMA mmap_size", [], |r| r.get(0))?))
        .unwrap();
    assert!(mapped > 1 << 30, "the readers map the file: {mapped}");
    let over = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let all: Vec<_> = (0..3)
        .map(|_| {
            let (readers, over) = (readers.clone(), over.clone());
            std::thread::spawn(move || {
                let mut reads = 0;
                while !over.load(std::sync::atomic::Ordering::SeqCst) {
                    let (rows, said, bytes): (i64, i64, i64) = readers
                        .with(|c| {
                            Ok(c.query_row(
                                "SELECT COUNT(*), (SELECT n FROM left_over), COALESCE(SUM(length(x)), 0) FROM fat",
                                [],
                                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                            )?)
                        })
                        .unwrap();
                    assert_eq!((rows, bytes), (said, said * 4000), "one state of the file");
                    reads += 1;
                }
                reads
            })
        })
        .collect();
    let size = || std::fs::metadata(db.path()).unwrap().len();
    let mut shrunk = 0;
    for _ in 0..4 {
        let tx = conn.transaction().unwrap();
        tx.execute_batch(
            "WITH RECURSIVE i(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM i WHERE n < 1500)
             INSERT INTO fat SELECT n, printf('%.4000c', 'x') FROM i;
             UPDATE left_over SET n = 1500;",
        )
        .unwrap();
        tx.commit().unwrap();
        let _ = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
        let full = size();
        for keep in [1000, 500, 0] {
            let tx = conn.transaction().unwrap();
            tx.execute("DELETE FROM fat WHERE n > ?1", [keep]).unwrap();
            tx.execute("UPDATE left_over SET n = ?1", [keep]).unwrap();
            tx.commit().unwrap();
            while crate::db::space::reclaim_batch(&conn).unwrap() > 0 {}
            let _ = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
        }
        shrunk += i32::from(size() < full);
    }
    over.store(true, std::sync::atomic::Ordering::SeqCst);
    for t in all {
        assert!(t.join().unwrap() > 0);
    }
    assert!(shrunk > 0, "the file did get shorter while it was read");
}
