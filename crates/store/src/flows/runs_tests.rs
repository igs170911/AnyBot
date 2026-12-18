//! Tests of the runs worked out from the flow events.

use serde_json::{Value, json};

use crate::test_support::temp_dir;
use crate::{Db, NewEvent};

async fn ev(db: &Db, kind: &str, body: Value) -> i64 {
    db.append(NewEvent::new(kind, "user", body.to_string()))
        .await
        .unwrap() as i64
}

// FR-wf-19, FR-wf-16
#[tokio::test]
async fn a_run_and_its_cards_are_read_from_the_events() {
    let db = Db::open(&temp_dir("flow-runs")).unwrap();
    let run = ev(
        &db,
        "flow.run",
        json!({ "flow_id": 7, "state": "running", "by": "manual", "version_id": 3, "input": "go" }),
    )
    .await;
    ev(
        &db,
        "flow.step",
        json!({ "run_id": run, "node": 2, "state": "running", "thread_id": 41 }),
    )
    .await;
    ev(
        &db,
        "flow.step",
        json!({ "run_id": run, "node": 2, "state": "done", "output": "news", "files": ["f1"] }),
    )
    .await;
    ev(
        &db,
        "flow.step",
        json!({ "run_id": run, "node": 3, "state": "skipped" }),
    )
    .await;
    ev(
        &db,
        "flow.run",
        json!({ "run_id": run, "flow_id": 7, "state": "done" }),
    )
    .await;
    let r = db.flow_run(run).await.unwrap().unwrap();
    assert_eq!(
        (
            r.state.as_str(),
            r.by.as_str(),
            r.version_id,
            r.input.as_str()
        ),
        ("done", "manual", Some(3), "go")
    );
    assert!(r.started_ms.is_some() && r.ended_ms.is_some());
    let steps = db.flow_steps(run).await.unwrap();
    assert_eq!(
        steps[0].thread_id,
        Some(41),
        "the conversation stays after the card is done"
    );
    assert!(db.thread_in_flow(41).await.unwrap());
    assert!(!db.thread_in_flow(42).await.unwrap());
    assert_eq!(
        (steps[0].output.as_str(), steps[0].files.clone()),
        ("news", vec!["f1".to_owned()])
    );
    assert!(steps[0].started_ms.is_some() && steps[0].ended_ms.is_some());
    assert_eq!(steps[1].state, "skipped");
    assert_eq!(
        db.last_flow_step(7, 2).await.unwrap().unwrap().output,
        "news"
    );
    assert!(db.last_flow_step(7, 3).await.unwrap().is_none());
}

// FR-wf-19
#[tokio::test]
async fn the_run_log_has_no_limit_and_reads_a_page_at_a_time() {
    let db = Db::open(&temp_dir("flow-runs-pages")).unwrap();
    for _ in 0..25 {
        ev(
            &db,
            "flow.run",
            json!({ "flow_id": 1, "state": "queued", "by": "schedule" }),
        )
        .await;
    }
    ev(
        &db,
        "flow.run",
        json!({ "flow_id": 1, "state": "refused", "by": "schedule" }),
    )
    .await;
    let first = db.flow_runs(1, None, 20).await.unwrap();
    assert_eq!(first.len(), 20);
    let rest = db.flow_runs(1, Some(first[19].id), 20).await.unwrap();
    assert_eq!(rest.len(), 5, "a refused run is not a run");
    assert_eq!(db.unfinished_flow_runs().await.unwrap().len(), 25);
}

#[tokio::test]
async fn the_runs_are_the_same_when_rebuilt_from_the_events() {
    let db = Db::open(&temp_dir("flow-runs-rebuild")).unwrap();
    let run = ev(
        &db,
        "flow.run",
        json!({ "flow_id": 2, "state": "running", "by": "manual" }),
    )
    .await;
    ev(
        &db,
        "flow.step",
        json!({ "run_id": run, "node": 2, "state": "waiting" }),
    )
    .await;
    ev(
        &db,
        "flow.run",
        json!({ "run_id": run, "flow_id": 2, "state": "waiting" }),
    )
    .await;
    let before = (
        db.flow_run(run).await.unwrap(),
        db.flow_steps(run).await.unwrap(),
    );
    db.rebuild_derived().await.unwrap();
    assert_eq!(
        (
            db.flow_run(run).await.unwrap(),
            db.flow_steps(run).await.unwrap()
        ),
        before
    );
}

#[tokio::test]
async fn latest_flow_runs_returns_the_newest_run_per_flow() {
    let db = Db::open(&temp_dir("flow-runs-latest")).unwrap();
    let r1 = ev(
        &db,
        "flow.run",
        json!({ "flow_id": 1, "state": "failed", "by": "manual" }),
    )
    .await;
    let r2 = ev(
        &db,
        "flow.run",
        json!({ "flow_id": 1, "state": "done", "by": "schedule" }),
    )
    .await;
    let r3 = ev(
        &db,
        "flow.run",
        json!({ "flow_id": 2, "state": "running", "by": "manual" }),
    )
    .await;
    assert_ne!(r1, r2);
    let latest = db.latest_flow_runs().await.unwrap();
    assert_eq!(latest.len(), 2);
    let f1 = latest.iter().find(|r| r.flow_id == 1).unwrap();
    let f2 = latest.iter().find(|r| r.flow_id == 2).unwrap();
    assert_eq!((f1.id, f1.state.as_str()), (r2, "done"));
    assert_eq!((f2.id, f2.state.as_str()), (r3, "running"));
}
