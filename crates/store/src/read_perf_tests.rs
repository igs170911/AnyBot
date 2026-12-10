//! How long the reads people feel take on a copy of the measurement fixture
//! (`target/perf-fixture/data`): opening the biggest thread, looking an activity up,
//! searching messages and notes, and making one backup. Run by hand with
//! `--ignored --nocapture`; prints the median of five runs (seven for the backup), never asserts.

use std::future::Future;
use std::time::{Duration, Instant};

use crate::perf_fixture_tests::{copy_tree, grown, tree_bytes};
use crate::{Db, TaskFilter};

async fn median<T, F: Future<Output = T>>(runs: usize, mut f: impl FnMut() -> F) -> Duration {
    let mut all = Vec::new();
    for _ in 0..runs {
        let t = Instant::now();
        let _ = f().await;
        all.push(t.elapsed());
    }
    all.sort();
    all[runs / 2]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "measurement on a real fixture; run by hand"]
async fn perf_reads_and_backup() {
    let dir = crate::test_support::temp_dir("perf-reads");
    copy_tree(&grown(), &dir);
    let opened = Instant::now();
    let db = Db::open(&dir).unwrap();
    let open = opened.elapsed();
    let (thread, rows): (i64, i64) = db
        .read(|c| {
            Ok(c.query_row(
                "SELECT thread_id, COUNT(*) FROM events WHERE thread_id IS NOT NULL
                 GROUP BY thread_id ORDER BY 2 DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await
        .unwrap();
    let size = crate::perf_fixture_tests::db_bytes(&dir);
    let page = median(5, || db.thread_page(thread, u64::MAX, 100)).await;
    let history = median(5, || db.thread_history(thread)).await;
    let log = median(5, || db.thread_log(thread)).await;
    let filter = || TaskFilter {
        query: Some("qqzzx".to_owned()),
        ..TaskFilter::default()
    };
    let activity = median(5, || db.list_tasks(filter(), 10)).await;
    let chat = median(5, || db.search_messages("http", None, 20)).await;
    let notes = median(5, || db.memory_search_text("\"the\"".to_owned(), None, 20)).await;
    let out = crate::test_support::temp_dir("perf-backups");
    let names: Vec<String> = (0..7).map(|i| format!("b{i}.db.zst")).collect();
    let mut n = 0;
    let backup = median(7, || {
        n += 1;
        db.backup_into(&out, &names[n - 1])
    })
    .await;
    println!(
        "PERF reads: open with migrations {open:?}; database file {} MB (biggest thread {rows} rows); thread_page {page:?}; \
         thread_history {history:?}; thread_log {log:?}; activity search {activity:?}; message search {chat:?}; \
         note search {notes:?}; one backup {backup:?}; set of 7 backups {} MB",
        size >> 20,
        tree_bytes(&out) >> 20,
    );
}
