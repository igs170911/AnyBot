//! How long the agent's everyday reads take on a copy of the measurement fixture
//! (`target/perf-fixture/grown`, made by the store's `perf_fixture_grow`): opening the
//! biggest thread in the chat view (its newest page and the length bar), what each turn
//! reads and builds its prompt from, and how a workflow card learns how its turn ended.
//! Run by hand with `cargo test -p anybot-agent --release perf_ -- --ignored --nocapture`;
//! prints the median of five runs, never asserts.

use std::future::Future;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anybot_store::Db;

use crate::Agent;
use crate::prompt::{Replay, build_messages_with};
use crate::test_support::{Fake, open_toolbox};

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

/// The fixture copied to a scratch folder, opened, with the thread that has most events.
async fn fixture(name: &str) -> (Db, i64) {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/perf-fixture/grown");
    let dir = anybot_store::scratch::path("agent-tests", name);
    copy_tree(&from, &dir);
    let db = Db::open(&dir).unwrap();
    let mut best = (0, 0);
    for t in 1..=4 {
        let n = db.thread_last_seq(t).await.unwrap();
        let rows = db.thread_history(t).await.unwrap().len();
        if n > 0 && rows > best.1 {
            best = (t, rows);
        }
    }
    (db, best.0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "measurement on a real fixture; run by hand"]
async fn perf_agent_reads() {
    let (db, thread) = fixture("perf-agent").await;
    let agent = Agent::with_toolbox(db.clone(), Arc::new(Fake::default()), open_toolbox());
    let t = db.get_thread(thread).await.unwrap().unwrap();
    let page = median(5, || agent.messages(thread, None, 50)).await;
    let bar = median(5, || agent.context_info(thread)).await;
    let read = median(5, || agent.prompt_recent(&t)).await;
    let history = agent.prompt_recent(&t).await.unwrap();
    let build = median(5, || async {
        let files = agent.load_files(&history).await.unwrap();
        build_messages_with("", &history, &files, Replay::default())
    })
    .await;
    let ended = median(5, || agent.turn_end(thread)).await;
    // where the time of the above goes: copying the events, reading every body as JSON, projecting
    let copy = median(5, || async { history.clone() }).await;
    let parse = median(5, || async {
        history
            .iter()
            .filter_map(|e| serde_json::from_str::<serde_json::Value>(&e.data.body).ok())
            .count()
    })
    .await;
    let projected = median(5, || async { crate::project(&history) }).await;
    println!(
        "PERF agent: thread {thread} ({} events read for the prompt); open page {page:?}; \
         length bar {bar:?}; prompt read {read:?}; prompt build {build:?}; turn end {ended:?}; \
         of which: copy {copy:?}, JSON of every body {parse:?}, projection {projected:?}",
        history.len()
    );
}
