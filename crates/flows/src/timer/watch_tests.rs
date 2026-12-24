//! Watching a page, on a clock the test moves by hand.

use std::sync::Arc;

use anybot_store::{Db, FlowRun, FlowWatch, NewEvent};
use serde_json::json;

use super::fake::FakeClock;
use super::{KIND, Timer};
use crate::engine::{Flows, QUEUE_MAX};
use crate::graph::Graph;
use crate::test_support::{Fake, settled};

const MIN: i64 = 60_000;
const HOUR: i64 = 60 * MIN;
const START: i64 = 1_796_601_600_000;

struct Rig {
    db: Db,
    fake: Fake,
    clock: Arc<FakeClock>,
    timer: Timer,
    flow: i64,
}

fn graph(url: &str, words: &str) -> String {
    let g: Graph = serde_json::from_value(json!({
        "nodes": [
            { "id": 1, "type": "trigger", "on": "watch",
              "rule": { "freq": "minutes", "every": 60 }, "watch": { "url": url, "words": words } },
            { "id": 2, "type": "model", "provider_id": 1, "model": "m", "prompt": "降價了嗎" }
        ],
        "edges": [{ "from": 1, "to": 2 }]
    }))
    .unwrap();
    serde_json::to_string(&g).unwrap()
}

async fn rig(name: &str, words: &str) -> Rig {
    let db = Db::open(&anybot_store::scratch::dir("watch-tests", name)).unwrap();
    let g = graph("shop.example/lamp", words);
    let flow = db.create_flow("降價", &g).await.unwrap().id;
    let fake = Fake::default();
    fake.with(|s| s.models.insert("m".into(), "yes".into()));
    let flows = Flows::new(db.clone(), Arc::new(fake.clone()));
    let clock = Arc::new(FakeClock::at(START));
    let timer = Timer::new(flows, clock.clone());
    timer.sync().await.unwrap();
    Rig {
        db,
        fake,
        clock,
        timer,
        flow,
    }
}

impl Rig {
    /// The page shows `page`; look at it `hours` after the start.
    async fn look(&self, hours: i64, page: Result<&str, &str>) -> Vec<FlowRun> {
        let page = page.map(str::to_owned).map_err(str::to_owned);
        self.fake.with(|s| s.page = Some(page));
        self.clock.set(START + hours * HOUR);
        self.timer.look(self.flow).await.unwrap();
        let runs = self.db.flow_runs(self.flow, None, 100).await.unwrap();
        for r in runs.iter().filter(|r| r.state != "queued") {
            settled(&self.db, r.id).await;
        }
        self.db.flow_runs(self.flow, None, 100).await.unwrap()
    }

    async fn row(&self) -> FlowWatch {
        self.db.flow_watch(self.flow).await.unwrap().unwrap()
    }
}

#[tokio::test]
async fn a_new_page_is_looked_at_right_away_and_then_by_its_rule() {
    let r = rig("first", "").await;
    r.fake.with(|s| s.page = Some(Ok("Lamp\nNT$990".into())));
    assert_eq!(r.timer.tick().await.unwrap(), Some(START + HOUR));
    for _ in 0..crate::test_support::WAIT_STEPS {
        if r.db.flow_watch(r.flow).await.unwrap().is_some() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    assert_eq!(r.row().await.seen.unwrap(), ["Lamp", "NT$990"]);
    assert_eq!(
        r.fake.with(|s| s.looked.clone()),
        ["https://shop.example/lamp"]
    );
    // the first look only remembers the page
    assert!(r.db.flow_runs(r.flow, None, 9).await.unwrap().is_empty());
    // a save that leaves the page alone does not look again
    r.timer.sync().await.unwrap();
    let job = r.db.job(KIND, r.flow).await.unwrap().unwrap();
    assert_eq!(job.next_ms, Some(START + HOUR));
    // another page does
    let other = graph("shop.example/chair", "");
    r.db.save_flow(r.flow, "降價", &other).await.unwrap();
    r.timer.sync().await.unwrap();
    let job = r.db.job(KIND, r.flow).await.unwrap().unwrap();
    assert_eq!(job.next_ms, Some(START));
}

// INV-watch-2: no run, and so no model, without a change
#[tokio::test]
async fn only_a_change_that_counts_starts_a_run() {
    let r = rig("change", "NT$").await;
    assert!(
        r.look(0, Ok("Lamp\nNT$990\nbuy\n5 minutes ago"))
            .await
            .is_empty()
    );
    assert!(
        r.look(1, Ok("Lamp\nNT$990\nbuy\n2 hours ago"))
            .await
            .is_empty()
    );
    assert!(r.look(2, Ok("Lamp, new\nNT$990\nbuy")).await.is_empty());
    assert_eq!(r.row().await.changed_ms, None);
    let runs = r.look(3, Ok("Lamp\nNT$790\nbuy")).await;
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].by, "watch");
    assert!(runs[0].input.contains("NT$990") && runs[0].input.contains("NT$790"));
    assert_eq!(r.row().await.changed_ms, Some(START + 3 * HOUR));
    // the same page again is no change
    assert_eq!(r.look(4, Ok("Lamp\nNT$790\nbuy")).await.len(), 1);
}

// INV-watch-3: a change the engine could not take is found again by the next look
#[tokio::test]
async fn a_change_is_not_lost_when_the_line_is_full() {
    let r = rig("full", "").await;
    r.look(0, Ok("a")).await;
    let waiting = json!({ "flow_id": r.flow, "state": "waiting", "by": "manual" });
    let queued = json!({ "flow_id": r.flow, "state": "queued", "by": "webhook" });
    let put = |b: serde_json::Value| {
        r.db.append(NewEvent::new("flow.run", "flow", b.to_string()))
    };
    put(waiting).await.unwrap();
    for _ in 0..QUEUE_MAX {
        put(queued.clone()).await.unwrap();
    }
    r.look(1, Ok("b")).await;
    assert_eq!(r.row().await.seen.unwrap(), ["a"]);
    for run in r.db.unfinished_flow_runs().await.unwrap() {
        r.timer.flows.stop(run.id).await.unwrap();
    }
    let runs = r.look(2, Ok("b")).await;
    assert_eq!(
        runs.iter()
            .filter(|x| x.by == "watch" && x.state == "done")
            .count(),
        1
    );
    assert_eq!(r.row().await.seen.unwrap(), ["b"]);
}

#[tokio::test]
async fn a_page_that_cannot_be_read_for_hours_pauses_and_a_new_address_goes_on() {
    let r = rig("unread", "").await;
    r.look(0, Ok("a")).await;
    for h in 1..=6 {
        r.look(h, Err("gone")).await;
        let job = r.db.job(KIND, r.flow).await.unwrap().unwrap();
        assert!(job.paused_ms.is_none(), "{h}");
    }
    // what it saw stays: a change while it could not be read is still found
    assert_eq!(r.row().await.seen.unwrap(), ["a"]);
    r.look(7, Err("gone")).await;
    let job = r.db.job(KIND, r.flow).await.unwrap().unwrap();
    assert!(
        job.paused_why.contains("flow_watch_failed"),
        "{}",
        job.paused_why
    );
    let other = graph("shop.example/chair", "");
    r.db.save_flow(r.flow, "降價", &other).await.unwrap();
    r.timer.sync().await.unwrap();
    let job = r.db.job(KIND, r.flow).await.unwrap().unwrap();
    assert!(job.paused_ms.is_none());
    assert!(r.look(8, Ok("chair")).await.is_empty());
}

// INV-watch-3: a change whose run a restart cut off goes on with the next look
#[tokio::test]
async fn a_change_is_not_lost_when_a_restart_cuts_its_run_off() {
    let r = rig("cut-off", "").await;
    r.look(0, Ok("a")).await;
    let done = r.look(1, Ok("b")).await;
    let ev = |b: serde_json::Value| NewEvent::new("flow.run", "flow", b.to_string());
    let version = done[0].version_id;
    let body = json!({ "flow_id": r.flow, "state": "running", "by": "watch", "version_id": version, "input": "b to c" });
    let run = r.db.append(ev(body)).await.unwrap() as i64;
    r.timer.flows.boot().await.unwrap();
    let state = |runs: &[FlowRun]| runs.iter().find(|x| x.id == run).unwrap().state.clone();
    let runs = r.db.flow_runs(r.flow, None, 9).await.unwrap();
    assert_eq!(state(&runs), "interrupted");
    let runs = r.look(2, Ok("b")).await;
    assert_eq!((runs.len(), state(&runs).as_str()), (2, "done"));
    assert_eq!(r.look(3, Ok("b")).await.len(), 2);
}

// INV-watch-3: a change whose run failed is told again, with what changed since
#[tokio::test]
async fn a_change_is_not_lost_when_its_run_fails() {
    let r = rig("failed", "").await;
    r.look(0, Ok("a")).await;
    let model = |a: Option<&str>| {
        r.fake.with(|s| {
            s.models.clear();
            s.models.extend(a.map(|a| ("m".into(), a.into())));
        });
    };
    model(None);
    let runs = r.look(1, Ok("b")).await;
    assert_eq!((runs.len(), runs[0].state.as_str()), (1, "failed"));
    model(Some("yes"));
    let runs = r.look(2, Ok("c")).await;
    assert_eq!((runs.len(), runs[0].state.as_str()), (2, "done"));
    for line in ["\na\n", "\nb\n", "\nc\n"] {
        assert!(runs[0].input.contains(line), "{}", runs[0].input);
    }
    assert_eq!(r.look(3, Ok("c")).await.len(), 2, "told once");
    // one that keeps failing pauses instead of being told for ever
    model(None);
    for h in 4..8 {
        if r.db
            .job(KIND, r.flow)
            .await
            .unwrap()
            .unwrap()
            .paused_ms
            .is_none()
        {
            r.look(h, Ok("d")).await;
        }
    }
    let job = r.db.job(KIND, r.flow).await.unwrap().unwrap();
    assert!(job.paused_why.contains("flow_failed_twice"));
    assert_eq!(r.db.flow_runs(r.flow, None, 9).await.unwrap().len(), 4);
}
