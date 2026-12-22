//! A restart in the middle of a run: the process is gone (its runtime shut
//! down mid-card) and a new engine opens the same database (FR-wf-17, NFR-wf-3).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anybot_store::Db;

use crate::engine::tests::{card, diamond, graph};
use crate::engine::{By, Flows};
use crate::error::Error;
use crate::graph::{Graph, Kind};
use crate::test_support::{Fake, WAIT_STEPS, finished, settled};

/// Start a run in a runtime of its own, wait until `ready` holds, then kill
/// that runtime as a crash would. Returns the run's id.
fn crash_during(
    dir: PathBuf,
    g: Graph,
    fake: Fake,
    queue: bool,
    ready: fn(&Db, i64) -> bool,
) -> (i64, i64) {
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let ids = rt.block_on(async {
            let db = Db::open(&dir).unwrap();
            let flow = db
                .create_flow("晨報", &serde_json::to_string(&g).unwrap())
                .await
                .unwrap();
            let flows = Flows::new(db.clone(), Arc::new(fake));
            let run = flows.run(flow.id, By::Manual, "go").await.unwrap();
            if queue {
                flows.run(flow.id, By::Schedule, "next").await.unwrap();
            }
            for _ in 0..WAIT_STEPS {
                if ready(&db, run) {
                    return (flow.id, run);
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            unreachable!("never got to the point of the crash")
        });
        rt.shutdown_background();
        ids
    })
    .join()
    .unwrap()
}

/// Ask the database from inside a runtime that is already going.
fn ask<T: Send + 'static>(f: impl Future<Output = T> + Send + 'static) -> T {
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(f)
    })
    .join()
    .unwrap()
}

fn state_of(db: &Db, run: i64, node: i64) -> String {
    let db = db.clone();
    ask(async move { db.flow_steps(run).await })
        .unwrap()
        .into_iter()
        .find(|s| s.node == node)
        .map(|s| s.state)
        .unwrap_or_default()
}

/// Card `node` runs and its conversation is on record: written just after it starts.
fn talks(db: &Db, run: i64, node: i64) -> bool {
    let db = db.clone();
    ask(async move { db.flow_steps(run).await })
        .unwrap()
        .iter()
        .any(|s| s.node == node && s.state == "running" && s.thread_id.is_some())
}

/// The run itself waits: written just after its card does.
fn waits(db: &Db, run: i64) -> bool {
    let db = db.clone();
    let r = ask(async move { db.flow_run(run).await }).unwrap();
    r.is_some_and(|r| r.state == "waiting")
}

// FR-wf-17, NFR-wf-3
#[tokio::test]
async fn a_run_cut_off_is_marked_interrupted_and_goes_on_without_redoing_cards() {
    let dir = anybot_store::scratch::dir("flows-tests", "resume-interrupted");
    let fake = Fake::default();
    fake.with(|s| s.held = vec![11]);
    let (flow, run) = crash_during(dir.clone(), diamond(), fake.clone(), false, |db, run| {
        state_of(db, run, 4) == "done" && talks(db, run, 3)
    });
    let db = Db::open(&dir).unwrap();
    let flows = Flows::new(db.clone(), Arc::new(fake.clone()));
    flows.boot().await.unwrap();
    let r = db.flow_run(run).await.unwrap().unwrap();
    assert!(
        r.state == "interrupted" && r.why.contains("flow_interrupted"),
        "{r:?}"
    );
    let steps = db.flow_steps(run).await.unwrap();
    assert_eq!(
        steps.iter().map(|s| s.state.as_str()).collect::<Vec<_>>(),
        ["done", "done", "interrupted", "done"]
    );
    let talk = steps[2].thread_id;
    assert!(talk.is_some(), "where it stopped is kept");
    assert!(matches!(flows.go_on(run, None).await, Err(Error::Wrong(_))));
    fake.let_go();
    flows.resume(run).await.unwrap();
    assert_eq!(settled(&db, run).await.state, "done");
    let mut bots: Vec<i64> = fake.with(|s| s.asks.iter().map(|a| a.bot).collect());
    bots.sort_unstable();
    assert_eq!(
        bots,
        [10, 11, 12, 13],
        "no card was done twice; 11 went on in its own conversation"
    );
    let steps = db.flow_steps(run).await.unwrap();
    assert_eq!(steps[2].thread_id, talk, "the same conversation");
    assert!(matches!(flows.resume(run).await, Err(Error::Wrong(_))));
    assert_eq!(flow, r.flow_id);
}

// FR-wf-17, FR-wf-8
#[tokio::test]
async fn a_run_waiting_for_the_person_still_waits_after_a_restart() {
    let dir = anybot_store::scratch::dir("flows-tests", "resume-waiting");
    let approve = card(
        2,
        Kind::Approve {
            prompt: "ok?".into(),
        },
    );
    let g = graph(
        vec![approve, crate::engine::tests::bot(3, 10)],
        &[(1, 2, None), (2, 3, None)],
    );
    let fake = Fake::default();
    let (_, run) = crash_during(dir.clone(), g, fake.clone(), false, |db, run| {
        waits(db, run) && state_of(db, run, 2) == "waiting"
    });
    let db = Db::open(&dir).unwrap();
    let flows = Flows::new(db.clone(), Arc::new(fake.clone()));
    flows.boot().await.unwrap();
    assert_eq!(db.flow_run(run).await.unwrap().unwrap().state, "waiting");
    flows.go_on(run, Some(2)).await.unwrap();
    assert_eq!(finished(&db, run).await.state, "done");
    assert!(fake.with(|s| s.asks[0].text.contains("go")));
}

// FR-wf-17, FR-wf-15
#[tokio::test]
async fn the_next_run_in_line_starts_after_a_restart_and_the_cut_one_waits_its_turn() {
    let dir = anybot_store::scratch::dir("flows-tests", "resume-queue");
    let g = graph(vec![crate::engine::tests::bot(2, 10)], &[(1, 2, None)]);
    let fake = Fake::default();
    fake.with(|s| s.held = vec![10]);
    let (flow, run) = crash_during(dir.clone(), g, fake.clone(), true, |db, run| {
        talks(db, run, 2)
    });
    let db = Db::open(&dir).unwrap();
    let flows = Flows::new(db.clone(), Arc::new(fake.clone()));
    flows.boot().await.unwrap();
    let next = db.flow_runs(flow, None, 5).await.unwrap()[0].clone();
    assert_eq!(
        (next.state.as_str(), next.input.as_str()),
        ("running", "next")
    );
    assert!(matches!(
        flows.resume(run).await,
        Err(Error::AlreadyRunning)
    ));
    fake.let_go();
    settled(&db, next.id).await;
    flows.resume(run).await.unwrap();
    assert_eq!(settled(&db, run).await.state, "done");
}
