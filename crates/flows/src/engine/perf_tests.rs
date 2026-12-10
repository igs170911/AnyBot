//! How long a workflow run of four Bot cards takes the engine on a copy of the measurement
//! fixture (`target/perf-fixture/grown`, made by the store's `perf_fixture_grow`), the Bots
//! answering at once: what each step reads and writes besides the Bot's own turn. Run by hand
//! with `cargo test -p anybot-flows --release perf_ -- --ignored --nocapture`; prints the
//! median of five runs, never asserts. The wait for the end polls every 10 ms, so a run is
//! never measured shorter than that.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use anybot_store::Db;

use super::tests::diamond;
use super::*;
use crate::test_support::{Fake, settled};

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if e.metadata().unwrap().is_dir() {
            copy_tree(&src, &dst);
        } else if !e.file_name().to_string_lossy().ends_with("-shm") {
            std::fs::copy(&src, &dst).unwrap();
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "measurement on a real fixture; run by hand"]
async fn perf_flow_steps() {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/perf-fixture/grown");
    let dir = anybot_store::scratch::dir("flows-tests", "perf-flow");
    copy_tree(&from, &dir);
    let db = Db::open(&dir).unwrap();
    let g = diamond();
    let flow = db
        .create_flow("perf", &serde_json::to_string(&g).unwrap())
        .await
        .unwrap();
    let flows = Flows::new(db.clone(), Arc::new(Fake::default()));
    let mut all = Vec::new();
    for _ in 0..5 {
        let t = Instant::now();
        let run = flows.run(flow.id, By::Manual, "go").await.unwrap();
        assert_eq!(settled(&db, run).await.state, "done");
        all.push(t.elapsed());
    }
    all.sort();
    println!("PERF flow: one run of 4 Bot cards {:?}", all[2]);
}
