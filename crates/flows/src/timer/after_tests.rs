//! Tests of what a run's end means: a Bot repairs what failed, and what works again goes on.

use serde_json::json;

use super::repairer;
use crate::engine::By;
use crate::graph::Graph;
use crate::timer::KIND;
use crate::timer::tests::{DAY, HOUR, MON_8, rig};

// INV-flow-3
#[tokio::test]
async fn a_failed_scheduled_run_is_given_to_its_bot_once_a_day() {
    let r = rig("repair").await;
    r.fake.with(|s| s.fails.insert(r.bot, "找不到檔案".into()));
    r.at(MON_8 + HOUR).await;
    let repairs = || {
        r.fake.with(|s| {
            let all = s.asks.iter().filter(|a| a.repair);
            all.cloned().collect::<Vec<_>>()
        })
    };
    let asks = repairs();
    assert_eq!(asks.len(), 1);
    assert_eq!(asks[0].bot, r.bot);
    assert!(asks[0].text.contains("找不到檔案") && asks[0].text.contains("競品週報"));
    // it fails again the same day (by the clock of this computer): paused, not asked again
    r.at(MON_8 + HOUR + DAY).await;
    let job = r.db.job(KIND, r.flow).await.unwrap().unwrap();
    assert!(job.paused_ms.is_some());
    assert_eq!(repairs().len(), 1);
    assert_eq!(r.events("flow.repair").await.len(), 1);
    // the repaired workflow is run and works: the schedule goes on
    r.fake.with(|s| s.fails.clear());
    let run = r.flows.run(r.flow, By::Bot(r.bot), "").await.unwrap();
    r.ended(run).await;
    let job = r.db.job(KIND, r.flow).await.unwrap().unwrap();
    assert_eq!((job.paused_ms, job.fails), (None, 0));
    assert!(job.next_ms.is_some());
}

// INV-flow-3
#[tokio::test]
async fn what_the_person_paused_stays_paused_and_what_they_stopped_is_not_repaired() {
    let r = rig("repair-not").await;
    let why = super::coded("flow_bot_stopped", &json!({}));
    r.fake.with(|s| s.fails.insert(r.bot, why));
    r.at(MON_8 + HOUR).await;
    assert_eq!(r.fake.with(|s| s.asks.len()), 1, "only the run itself");
    r.fake.with(|s| s.fails.clear());
    r.timer.pause(r.flow).await.unwrap();
    let run = r.flows.run(r.flow, By::Manual, "").await.unwrap();
    r.ended(run).await;
    let job = r.db.job(KIND, r.flow).await.unwrap().unwrap();
    assert!(job.paused_ms.is_some());
}

#[test]
fn the_bot_of_the_failed_card_repairs_else_the_first() {
    let g: Graph = serde_json::from_value(json!({ "nodes": [
        { "id": 1, "type": "trigger" },
        { "id": 2, "type": "bot", "bot": 4 },
        { "id": 3, "type": "bot", "bot": 5 },
        { "id": 4, "type": "output" }
    ]}))
    .unwrap();
    assert_eq!(repairer(&g, Some(3)), Some(5));
    assert_eq!(repairer(&g, Some(4)), Some(4));
    assert_eq!(repairer(&Graph::default(), None), None);
}
