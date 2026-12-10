//! How long every other write waits while the hourly upkeep runs, on a copy of the
//! measurement fixture (`target/perf-fixture/grown`, see
//! `perf_fixture_tests`). Run by hand with `--ignored --nocapture`; prints, never asserts.

use std::time::{Duration, Instant};

use super::*;
use crate::NewEvent;
use crate::perf_fixture_tests::{copy_tree, db_bytes, grown};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "measurement on a real fixture; run by hand"]
async fn perf_tidy_write_stall() {
    let dir = crate::test_support::temp_dir("perf-tidy");
    copy_tree(&grown(), &dir);
    let db = Db::open(&dir).unwrap();
    let before = db_bytes(&dir);
    // a day of deletions: about two rows in five are gone, so the file has holes to give back
    let gone = db
        .write(|c| Ok(c.execute("DELETE FROM events WHERE seq % 5 < 2", [])?))
        .await
        .unwrap();
    let churned = db_bytes(&dir);
    let (tx, mut rx) = tokio::sync::oneshot::channel::<()>();
    let probe = {
        let db = db.clone();
        tokio::spawn(async move {
            let mut worst = Duration::ZERO;
            let mut all = Vec::new();
            while rx.try_recv().is_err() {
                let t = Instant::now();
                let _ = db
                    .append(NewEvent::new("note.perf", "system", "{}".to_owned()))
                    .await;
                let took = t.elapsed();
                worst = worst.max(took);
                all.push(took);
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            (worst, all.len())
        })
    };
    tokio::time::sleep(Duration::from_millis(200)).await;
    let t = Instant::now();
    let out = db
        .tidy_events(1_700_000_000_000 + 50_000_000, DETAIL_CAP)
        .await
        .unwrap();
    let tidy_took = t.elapsed();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let _ = tx.send(());
    let (worst, writes) = probe.await.unwrap();
    println!(
        "PERF tidy: start {} MB, after delete of {gone} rows {} MB, after tidy {} MB; \
         tidy {tidy_took:?}; {writes} probe writes, worst {worst:?}; {out:?}",
        before >> 20,
        churned >> 20,
        db_bytes(&dir) >> 20
    );
}
