//! Unit tests for `drive`.
use crate::engine::tests::{bot, diamond, graph};
use crate::engine::{By, QUEUE_MAX};
use crate::error::Error;
use crate::test_support::{settled, setup};

// FR-wf-15
#[tokio::test]
async fn one_run_at_a_time_the_rest_wait_in_line_up_to_ten() {
    let g = graph(vec![bot(2, 10)], &[(1, 2, None)]);
    let (db, flows, fake, flow) = setup("drive-queue", &g).await;
    fake.with(|s| s.held = vec![10]);
    let first = flows.run(flow, By::Manual, "").await.unwrap();
    fake.open(1).await;
    assert!(matches!(
        flows.run(flow, By::Bot(3), "").await,
        Err(Error::AlreadyRunning)
    ));
    let mut queued = Vec::new();
    for _ in 0..QUEUE_MAX {
        queued.push(flows.run(flow, By::Schedule, "tick").await.unwrap());
    }
    assert!(matches!(
        flows.run(flow, By::Webhook, "").await,
        Err(Error::QueueFull)
    ));
    let refused = db
        .read_since(0, 500)
        .await
        .unwrap()
        .into_iter()
        .filter(|e| e.data.body.contains("refused"))
        .count();
    assert_eq!(
        refused, 1,
        "the refusal is written for the notification (#133)"
    );
    assert_eq!(
        db.flow_run(queued[0]).await.unwrap().unwrap().state,
        "queued"
    );
    fake.let_go();
    settled(&db, first).await;
    for q in &queued {
        let r = settled(&db, *q).await;
        assert_eq!(
            (r.state.as_str(), r.by.as_str(), r.input.as_str()),
            ("done", "schedule", "tick")
        );
    }
    assert_eq!(fake.with(|s| s.most_open), 1, "never two runs at once");
}

// FR-wf-16
#[tokio::test]
async fn stop_ends_the_run_its_bots_and_the_line() {
    let (db, flows, fake, flow) = setup("drive-stop", &diamond()).await;
    fake.with(|s| s.held = vec![11, 12]);
    let run = flows.run(flow, By::Manual, "").await.unwrap();
    let waiting = flows.run(flow, By::Schedule, "").await.unwrap();
    fake.open(2).await;
    flows.stop(run).await.unwrap();
    let r = settled(&db, run).await;
    assert!(
        r.state == "stopped" && r.why.contains("flow_stopped"),
        "{r:?}"
    );
    assert_eq!(
        db.flow_run(waiting).await.unwrap().unwrap().state,
        "stopped"
    );
    let steps = db.flow_steps(run).await.unwrap();
    assert_eq!(
        steps.iter().map(|s| s.state.as_str()).collect::<Vec<_>>(),
        ["done", "done", "stopped", "stopped"]
    );
    let mut stopped = fake.with(|s| s.stopped.clone());
    stopped.sort_unstable();
    assert_eq!(stopped, [1001, 1002]);
    assert!(matches!(flows.stop(12345).await, Err(Error::NoRun)));
}

// FR-wf-16
#[tokio::test]
async fn a_failed_card_fails_the_run_and_nothing_after_it_starts() {
    let (db, flows, fake, flow) = setup("drive-fail", &diamond()).await;
    fake.with(|s| {
        s.fails.insert(
            11,
            "@i18n:{\"code\":\"flow_bot_gone\",\"params\":{}}".into(),
        );
    });
    let run = flows.run(flow, By::Manual, "").await.unwrap();
    let r = settled(&db, run).await;
    assert!(
        r.state == "failed" && r.why.contains("flow_bot_gone"),
        "{r:?}"
    );
    let steps = db.flow_steps(run).await.unwrap();
    assert_eq!(
        steps.iter().map(|s| s.state.as_str()).collect::<Vec<_>>(),
        ["done", "done", "failed", "done"]
    );
    assert!(
        fake.with(|s| s.asks.iter().all(|a| a.bot != 13)),
        "the join never starts"
    );
}
