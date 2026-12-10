//! Tests of the engine with scripted Bots (the timing must be exact).

use super::*;
use crate::graph::{Judge, Kind, Node, Port};
use crate::test_support::{settled, setup};

pub(super) fn card(id: NodeId, kind: Kind) -> Node {
    Node {
        id,
        x: 0.0,
        y: 0.0,
        kind,
    }
}

pub(super) fn bot(id: NodeId, bot: i64) -> Node {
    card(
        id,
        Kind::Bot {
            bot,
            task: format!("task {id}"),
            files: false,
        },
    )
}

pub(super) fn graph(nodes: Vec<Node>, lines: &[(NodeId, NodeId, Option<Port>)]) -> Graph {
    let mut g = Graph::new();
    g.nodes.extend(nodes);
    for (a, b, p) in lines {
        g.connect(*a, *b, *p).unwrap();
    }
    g
}

/// 1 → 2(bot 10) → {3(bot 11), 4(bot 12)} → 5(bot 13)
pub(super) fn diamond() -> Graph {
    graph(
        vec![bot(2, 10), bot(3, 11), bot(4, 12), bot(5, 13)],
        &[
            (1, 2, None),
            (2, 3, None),
            (2, 4, None),
            (3, 5, None),
            (4, 5, None),
        ],
    )
}

// FR-wf-12, FR-wf-5
#[tokio::test]
async fn branches_run_at_once_and_the_join_waits_for_both() {
    let (db, flows, fake, flow) = setup("engine-diamond", &diamond()).await;
    fake.with(|s| s.held = vec![11, 12]);
    let run = flows.run(flow, By::Manual, "go").await.unwrap();
    fake.open(2).await;
    assert_eq!(fake.with(|s| s.asks.len()), 3, "the join has not started");
    fake.let_go();
    assert_eq!(settled(&db, run).await.state, "done");
    let asks = fake.with(|s| s.asks.clone());
    assert_eq!(
        asks.iter().map(|a| a.bot).collect::<Vec<_>>(),
        [10, 11, 12, 13]
    );
    assert_eq!(
        asks.iter().map(|a| a.step).collect::<Vec<_>>(),
        [1, 2, 3, 4]
    );
    assert!(
        asks[0].text.contains("go"),
        "the trigger's input goes to the first step"
    );
    let last = &asks[3].text;
    let (a, b) = (last.find("answer from 11"), last.find("answer from 12"));
    assert!(a.is_some() && a < b, "results joined in card order: {last}");
    assert_eq!(asks[3].files, ["file-11", "file-12"]);
    let steps = db.flow_steps(run).await.unwrap();
    assert!(steps.iter().all(|s| s.state == "done"));
    assert_eq!(steps[1].thread_id, Some(1000));
}

// NFR-wf-2
#[tokio::test]
async fn the_same_picture_runs_the_same_wherever_the_cards_sit() {
    let (db, flows, fake, flow) = setup("engine-places", &diamond()).await;
    let mut seed: u64 = 7;
    let mut seen = None;
    for _ in 0..100 {
        let mut g = diamond();
        for n in &mut g.nodes {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            n.x = (seed >> 33) as f64 % 1500.0;
            n.y = (seed >> 13) as f64 % 900.0;
        }
        db.save_flow(flow, "晨報", &serde_json::to_string(&g).unwrap())
            .await
            .unwrap();
        fake.with(|s| s.asks.clear());
        let run = flows.run(flow, By::Manual, "").await.unwrap();
        assert_eq!(settled(&db, run).await.state, "done");
        let asks: Vec<(i64, usize, String)> = fake.with(|s| {
            let mut v: Vec<_> = s
                .asks
                .iter()
                .map(|a| (a.bot, a.step, a.text.clone()))
                .collect();
            // the two branches start together; which call lands first is not the order
            v[1..3].sort();
            v
        });
        let steps: Vec<(i64, String)> = db
            .flow_steps(run)
            .await
            .unwrap()
            .into_iter()
            .map(|s| (s.node, s.output))
            .collect();
        let now = (asks, steps);
        assert!(seen.as_ref().is_none_or(|s| *s == now), "differs: {now:?}");
        seen = Some(now);
    }
}

// FR-wf-7, FR-wf-12
#[tokio::test]
async fn a_condition_takes_one_way_with_its_reason_and_the_other_is_not_waited_for() {
    let check = card(
        2,
        Kind::Check {
            judge: Judge::Model {
                provider_id: 1,
                model: "m".into(),
            },
            condition: "long enough".into(),
        },
    );
    let g = graph(
        vec![check, bot(3, 11), bot(4, 12), bot(5, 13)],
        &[
            (1, 2, None),
            (2, 3, Some(Port::Yes)),
            (2, 4, Some(Port::No)),
            (3, 5, None),
            (4, 5, None),
        ],
    );
    let (db, flows, fake, flow) = setup("engine-check", &g).await;
    fake.with(|s| s.models.insert("m".into(), "否：太短".into()));
    let run = flows.run(flow, By::Manual, "draft").await.unwrap();
    assert_eq!(settled(&db, run).await.state, "done");
    let bots: Vec<i64> = fake.with(|s| s.asks.iter().map(|a| a.bot).collect());
    assert_eq!(bots, [12, 13]);
    let asks = fake.with(|s| s.asks.clone());
    assert!(
        asks[0].text.contains("draft") && asks[0].text.contains("太短"),
        "{}",
        asks[0].text
    );
    let steps = db.flow_steps(run).await.unwrap();
    assert_eq!(
        steps.iter().map(|s| s.state.as_str()).collect::<Vec<_>>(),
        ["done", "done", "skipped", "done", "done"]
    );
    assert_eq!(steps[1].port.as_deref(), Some("no"));
}

// FR-wf-7
#[tokio::test]
async fn no_without_a_line_stops_the_run_and_an_unclear_answer_fails() {
    let check = card(
        2,
        Kind::Check {
            judge: Judge::Bot { bot: 11 },
            condition: "has links".into(),
        },
    );
    let g = graph(
        vec![check, bot(3, 12)],
        &[(1, 2, None), (2, 3, Some(Port::Yes))],
    );
    let (db, flows, fake, flow) = setup("engine-check-fail", &g).await;
    fake.with(|s| s.answers.insert(11, "否：第三則沒有連結".into()));
    let run = flows.run(flow, By::Manual, "").await.unwrap();
    let r = settled(&db, run).await;
    assert_eq!(r.state, "stopped", "not a failure: {}", r.why);
    assert!(
        r.why.contains("flow_check_no") && r.why.contains("第三則沒有連結"),
        "{}",
        r.why
    );
    let steps = db.flow_steps(run).await.unwrap();
    assert_eq!(
        steps.iter().find(|s| s.node == 2).map(|s| s.state.as_str()),
        Some("stopped")
    );
    assert_eq!(
        steps.iter().find(|s| s.node == 3).map(|s| s.state.as_str()),
        Some("skipped")
    );
    fake.with(|s| s.answers.insert(11, "大概可以吧".into()));
    let run = flows.run(flow, By::Manual, "").await.unwrap();
    let r = settled(&db, run).await;
    assert!(
        r.why.contains("flow_check_unclear") && r.why.contains("大概可以吧"),
        "{}",
        r.why
    );
    assert_eq!(
        fake.with(|s| s.asks.iter().filter(|a| a.bot == 12).count()),
        0
    );
}

// FR-wf-8
#[tokio::test]
async fn a_run_waits_for_the_person_then_goes_on_or_stops() {
    let approve = card(
        3,
        Kind::Approve {
            prompt: "send it?".into(),
        },
    );
    let g = graph(
        vec![bot(2, 10), approve, bot(4, 11)],
        &[(1, 2, None), (2, 3, None), (3, 4, None)],
    );
    let (db, flows, fake, flow) = setup("engine-approve", &g).await;
    let run = flows.run(flow, By::Manual, "").await.unwrap();
    assert_eq!(settled(&db, run).await.state, "waiting");
    assert_eq!(db.flow_steps(run).await.unwrap()[2].state, "waiting");
    assert!(matches!(
        flows.run(flow, By::Manual, "").await,
        Err(Error::AlreadyRunning)
    ));
    flows.go_on(run, None).await.unwrap();
    assert_eq!(settled(&db, run).await.state, "done");
    let asks = fake.with(|s| s.asks.clone());
    assert!(
        asks[1].text.contains("answer from 10"),
        "the result passes the approval"
    );
    let again = flows.run(flow, By::Manual, "").await.unwrap();
    assert_eq!(settled(&db, again).await.state, "waiting");
    flows.stop(again).await.unwrap();
    let r = db.flow_run(again).await.unwrap().unwrap();
    assert!(r.state == "stopped" && r.why.contains("flow_stopped"));
    assert_eq!(db.flow_steps(again).await.unwrap()[2].state, "stopped");
    assert!(matches!(
        flows.go_on(again, None).await,
        Err(Error::Wrong(_))
    ));
}

// FR-wf-13
#[tokio::test]
async fn nothing_after_the_trigger_is_not_run_and_loose_cards_are_left_out() {
    let (db, flows, fake, flow) = setup("engine-nothing", &Graph::new()).await;
    assert!(matches!(
        flows.run(flow, By::Manual, "").await,
        Err(Error::NoSteps)
    ));
    assert!(
        db.flow_runs(flow, None, 10).await.unwrap().is_empty(),
        "no run is written"
    );
    let g = graph(vec![bot(2, 10), bot(3, 11)], &[(1, 2, None)]);
    db.save_flow(flow, "w", &serde_json::to_string(&g).unwrap())
        .await
        .unwrap();
    let run = flows.run(flow, By::Manual, "").await.unwrap();
    assert_eq!(settled(&db, run).await.state, "done");
    assert_eq!(fake.with(|s| s.asks.len()), 1);
    assert!(matches!(
        flows.run(99, By::Manual, "").await,
        Err(Error::NoFlow)
    ));
}

// FR-wf-18
#[tokio::test]
async fn a_change_while_running_waits_for_the_next_run() {
    let g = graph(vec![bot(2, 10), bot(3, 11)], &[(1, 2, None), (2, 3, None)]);
    let (db, flows, fake, flow) = setup("engine-version", &g).await;
    fake.with(|s| s.held = vec![10]);
    let run = flows.run(flow, By::Manual, "").await.unwrap();
    fake.open(1).await;
    let mut changed = g.clone();
    changed.nodes[2] = card(
        3,
        Kind::Bot {
            bot: 11,
            task: "new task".into(),
            files: false,
        },
    );
    db.save_flow(flow, "w", &serde_json::to_string(&changed).unwrap())
        .await
        .unwrap();
    fake.let_go();
    assert_eq!(settled(&db, run).await.state, "done");
    assert!(fake.with(|s| s.asks[1].text.starts_with("task 3")));
    let next = flows.run(flow, By::Manual, "").await.unwrap();
    settled(&db, next).await;
    assert!(fake.with(|s| s.asks[3].text.starts_with("new task")));
}
