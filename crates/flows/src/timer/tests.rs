//! The timer on a clock the test moves by hand, with the scripted Bots.

use std::sync::Arc;
use std::time::Duration;

use anybot_store::{Db, FlowRun, NewBot, NewEvent};
use serde_json::{Value, json};

use super::fake::FakeClock;
use super::{KIND, Timer};
use crate::engine::{By, Flows};
use crate::graph::Graph;
use crate::test_support::{Fake, WAIT_STEPS, settled};

const MIN: i64 = 60_000;
pub(super) const HOUR: i64 = 60 * MIN;
pub(super) const DAY: i64 = 24 * HOUR;
/// Monday 2026-12-07 08:00 in Taipei.
pub(super) const MON_8: i64 = 1_796_601_600_000;

pub(super) struct Rig {
    pub(super) db: Db,
    pub(super) flows: Flows,
    pub(super) fake: Fake,
    pub(super) clock: Arc<FakeClock>,
    pub(super) timer: Timer,
    pub(super) flow: i64,
    pub(super) bot: i64,
}

fn graph(bot: i64, rule: &Value) -> Graph {
    serde_json::from_value(json!({
        "nodes": [
            { "id": 1, "type": "trigger", "on": "schedule", "rule": rule },
            { "id": 2, "type": "bot", "bot": bot, "task": "查競品價格" }
        ],
        "edges": [{ "from": 1, "to": 2 }]
    }))
    .unwrap()
}

/// The clock times of the tests are Taipei's (FR-set-14).
pub(crate) async fn taipei(db: &Db) {
    db.set_setting(
        anybot_tools::TIMEZONE,
        anybot_store::Target::System,
        json!("Asia/Taipei"),
        "t",
    )
    .await
    .unwrap();
}

pub(super) async fn rig(name: &str) -> Rig {
    let db = Db::open(&anybot_store::scratch::dir("timer-tests", name)).unwrap();
    let bot = db
        .create_bot(NewBot {
            name: "研究助理".into(),
            description: String::new(),
            instructions: String::new(),
            face: anybot_core::face_from_name("研究助理"),
            pinned: false,
            sort: None,
            group_id: None,
        })
        .await
        .unwrap()
        .id;
    let rule = json!({ "freq": "days", "time": "09:00" });
    let g = serde_json::to_string(&graph(bot, &rule)).unwrap();
    let flow = db.create_flow("競品週報", &g).await.unwrap().id;
    taipei(&db).await;
    let fake = Fake::default();
    let flows = Flows::new(db.clone(), Arc::new(fake.clone()));
    let clock = Arc::new(FakeClock::at(MON_8));
    let timer = Timer::new(flows.clone(), clock.clone());
    timer.sync().await.unwrap();
    Rig {
        db,
        flows,
        fake,
        clock,
        timer,
        flow,
        bot,
    }
}

impl Rig {
    async fn runs(&self) -> Vec<FlowRun> {
        let mut r = self.db.flow_runs(self.flow, None, 100).await.unwrap();
        r.reverse();
        r
    }

    /// Move the clock, tick, and wait for the runs that started to settle
    /// and their drivers to finish (failures in a row and pausing are
    /// counted after a run's state is written, so its state alone is not enough).
    pub(super) async fn at(&self, ms: i64) -> Vec<FlowRun> {
        self.clock.set(ms);
        self.timer.tick().await.unwrap();
        for r in self.runs().await {
            settled(&self.db, r.id).await;
            self.ended(r.id).await;
        }
        self.runs().await
    }

    pub(super) async fn ended(&self, run: i64) {
        for _ in 0..WAIT_STEPS {
            if !self.flows.driving(run) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        unreachable!("run {run}'s driver did not finish");
    }

    pub(super) async fn events(&self, kind: &str) -> Vec<Value> {
        let all = self.db.read_since(0, 1000).await.unwrap();
        all.into_iter()
            .filter(|e| e.data.kind == kind)
            .map(|e| serde_json::from_str(&e.data.body).unwrap())
            .collect()
    }
}

// FR-sch-4, NFR-sch-1, FR-sch-5
#[tokio::test]
async fn a_time_that_comes_starts_a_run_within_five_seconds() {
    let r = rig("on-time").await;
    let job = r.db.job(KIND, r.flow).await.unwrap().unwrap();
    assert_eq!(job.next_ms, Some(MON_8 + HOUR));
    assert!(r.at(MON_8 + HOUR - 1000).await.is_empty());
    let runs = r.at(MON_8 + HOUR + 3000).await;
    assert_eq!(runs.len(), 1);
    assert_eq!(
        (runs[0].by.as_str(), runs[0].state.as_str()),
        ("schedule", "done")
    );
    assert!(runs[0].created_ms > 0);
    let ask = r.fake.with(|s| s.asks[0].clone());
    assert!(ask.scheduled, "titled 〔排程〕");
    assert_eq!(ask.text, "查競品價格");
    let job = r.db.job(KIND, r.flow).await.unwrap().unwrap();
    assert_eq!(job.next_ms, Some(MON_8 + HOUR + DAY));
    // the timer running on its own wakes when the clock gets there
    r.timer.clone().spawn();
    r.clock.set(MON_8 + HOUR + DAY);
    for _ in 0..WAIT_STEPS {
        if r.runs().await.len() == 2 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    unreachable!("the timer did not wake");
}

// FR-sch-8, NFR-sch-3: off (or asleep) for three days, the times that went by
// make one ordinary scheduled run, nothing noted as missed; an old graph that
// still says "missed": "skip" loads and runs the same
#[tokio::test]
async fn times_that_went_by_while_off_make_one_ordinary_run() {
    let r = rig("late").await;
    let old = json!({
        "nodes": [
            { "id": 1, "type": "trigger", "on": "schedule",
              "rule": { "freq": "days", "time": "09:00" }, "missed": "skip" },
            { "id": 2, "type": "bot", "bot": r.bot, "task": "查競品價格" }
        ],
        "edges": [{ "from": 1, "to": 2 }]
    });
    r.db.save_flow(r.flow, "競品週報", &old.to_string())
        .await
        .unwrap();
    let thu_10 = MON_8 + 3 * DAY + 2 * HOUR;
    let runs = r.at(thu_10).await;
    assert_eq!(runs.len(), 1, "run once, not once per time");
    assert_eq!(
        (runs[0].by.as_str(), runs[0].state.as_str()),
        ("schedule", "done")
    );
    assert_eq!(r.at(thu_10 + MIN).await.len(), 1, "nothing more");
    let job = r.db.job(KIND, r.flow).await.unwrap().unwrap();
    assert_eq!(job.next_ms, Some(MON_8 + HOUR + 4 * DAY));
}

// FR-sch-9
#[tokio::test]
async fn a_paused_schedule_does_not_run_and_goes_on_from_now() {
    let r = rig("pause").await;
    r.timer.pause(r.flow).await.unwrap();
    assert!(r.at(MON_8 + 2 * DAY + 2 * HOUR).await.is_empty());
    r.timer.resume(r.flow).await.unwrap();
    let job = r.db.job(KIND, r.flow).await.unwrap().unwrap();
    assert_eq!(
        job.next_ms,
        Some(MON_8 + HOUR + 3 * DAY),
        "Thursday, not made up"
    );
    assert!(r.at(MON_8 + 2 * DAY + 3 * HOUR).await.is_empty());
    let paused: Vec<bool> = r
        .events("flow.schedule")
        .await
        .iter()
        .map(|e| e["paused"].as_bool().unwrap())
        .collect();
    assert_eq!(paused, [true, false]);
    let none = Timer::new(r.flows.clone(), r.clock.clone());
    r.db.save_flow(r.flow, "x", &serde_json::to_string(&Graph::new()).unwrap())
        .await
        .unwrap();
    assert!(matches!(
        none.pause(r.flow).await,
        Err(crate::Error::NotScheduled)
    ));
}

// FR-sch-10, FR-sch-12, FR-sch-5
#[tokio::test]
async fn two_failures_in_a_row_pause_it_and_the_reason_goes_along() {
    let r = rig("fails").await;
    r.fake.with(|s| s.fails.insert(r.bot, "模型逾時".into()));
    let runs = r.at(MON_8 + HOUR).await;
    assert_eq!(runs[0].state, "failed");
    // the person's own run does not count
    let manual = r.flows.run(r.flow, By::Manual, "").await.unwrap();
    assert_eq!(settled(&r.db, manual).await.state, "failed");
    r.ended(manual).await;
    let job = r.db.job(KIND, r.flow).await.unwrap().unwrap();
    assert_eq!(
        (job.fails, job.next_ms),
        (1, Some(MON_8 + HOUR + DAY)),
        "a manual run keeps the next time"
    );
    r.at(MON_8 + HOUR + DAY).await;
    let ask = r.fake.with(|s| {
        let own: Vec<_> = s.asks.iter().filter(|a| !a.repair).collect();
        own[2].text.clone()
    });
    assert!(ask.contains("上一次") && ask.contains("模型逾時"), "{ask}");
    let job = r.db.job(KIND, r.flow).await.unwrap().unwrap();
    assert!(job.paused_ms.is_some());
    assert!(
        job.paused_why.contains("flow_failed_twice"),
        "{}",
        job.paused_why
    );
    assert!(job.paused_why.contains("模型逾時"));
    assert_eq!(
        r.at(MON_8 + HOUR + 2 * DAY).await.len(),
        3,
        "paused: no more"
    );
}

// FR-sch-17
#[tokio::test]
async fn the_same_answer_but_for_the_date_is_marked_unchanged() {
    let r = rig("unchanged").await;
    let answer = |t: &str| r.fake.with(|s| s.answers.insert(r.bot, t.into()));
    answer("12/07 特斯拉新聞 3 則");
    r.at(MON_8 + HOUR).await;
    answer("12/08 特斯拉新聞 3 則");
    r.at(MON_8 + HOUR + DAY).await;
    answer("12/09 特斯拉新聞 4 則");
    let runs = r.at(MON_8 + HOUR + 2 * DAY).await;
    let marks: Vec<bool> = runs.iter().map(|x| x.unchanged).collect();
    assert_eq!(marks, [false, true, false]);
}

// FR-sch-18: the run a restart cut off goes on at the next time
#[tokio::test]
async fn a_cut_off_run_goes_on_at_the_next_time_instead_of_a_new_one() {
    let r = rig("cut-off").await;
    let v =
        r.db.keep_flow_version(r.flow, "run")
            .await
            .unwrap()
            .unwrap();
    let ev = |kind: &str, b: Value| NewEvent::new(kind, "flow", b.to_string());
    let body = json!({ "flow_id": r.flow, "state": "running", "by": "schedule", "version_id": v });
    let run = r.db.append(ev("flow.run", body)).await.unwrap() as i64;
    let step = json!({ "run_id": run, "node": 1, "state": "done", "output": "" });
    r.db.append(ev("flow.step", step)).await.unwrap();
    let step = json!({ "run_id": run, "node": 2, "state": "running", "thread_id": 1000 });
    r.db.append(ev("flow.step", step)).await.unwrap();
    r.flows.boot().await.unwrap();
    assert_eq!(r.runs().await[0].state, "interrupted");
    let runs = r.at(MON_8 + HOUR).await;
    assert_eq!(runs.len(), 1, "no new run");
    assert_eq!(runs[0].state, "done");
    assert!(
        r.fake.with(|s| s.asks.is_empty()),
        "the same conversation, not a new one"
    );
}

// exceptions: the Bot is gone
#[tokio::test]
async fn a_schedule_whose_bot_is_gone_pauses_instead_of_running() {
    let r = rig("bot-gone").await;
    r.db.delete_bot(r.bot).await.unwrap();
    assert!(r.at(MON_8 + HOUR).await.is_empty());
    let job = r.db.job(KIND, r.flow).await.unwrap().unwrap();
    assert!(job.paused_why.contains("flow_bot_gone"));
}

// FR-sch-1: the job table follows the workflows
#[tokio::test]
async fn a_changed_rule_counts_from_now_and_a_manual_trigger_drops_the_job() {
    let r = rig("sync").await;
    r.clock.set(MON_8 + 30 * MIN);
    let rule = json!({ "freq": "minutes", "every": 5 });
    let g = serde_json::to_string(&graph(r.bot, &rule)).unwrap();
    r.db.save_flow(r.flow, "競品週報", &g).await.unwrap();
    r.timer.sync().await.unwrap();
    let job = r.db.job(KIND, r.flow).await.unwrap().unwrap();
    assert_eq!(
        (job.anchor_ms, job.next_ms),
        (MON_8 + 30 * MIN, Some(MON_8 + 35 * MIN))
    );
    r.db.save_flow(
        r.flow,
        "競品週報",
        &serde_json::to_string(&Graph::new()).unwrap(),
    )
    .await
    .unwrap();
    r.timer.sync().await.unwrap();
    assert!(r.db.job(KIND, r.flow).await.unwrap().is_none());
}

// FR-set-14
/// Another time zone picked: 09:00 is 09:00 there, worked out again at once.
#[tokio::test]
async fn a_new_time_zone_moves_the_next_time() {
    let r = rig("rezone").await;
    let job = r.db.job(KIND, r.flow).await.unwrap().unwrap();
    assert_eq!(job.next_ms, Some(MON_8 + HOUR));
    r.db.set_setting(
        anybot_tools::TIMEZONE,
        anybot_store::Target::System,
        json!("Asia/Tokyo"),
        "t",
    )
    .await
    .unwrap();
    r.timer.rezone().await.unwrap();
    let job = r.db.job(KIND, r.flow).await.unwrap().unwrap();
    // 09:00 in Tokyo is 08:00 in Taipei
    assert_eq!(job.next_ms, Some(MON_8 + DAY));
    assert_eq!(job.anchor_ms, MON_8);
}

use proptest::prelude::*;

proptest! {
    // INV-sched-7: with the clock moved to any moments (a restart, a night asleep, the same
    // moment twice) and the timer asked each time, a due time starts exactly one run and a
    // time that is not due starts none, and what the job says is next is always after now.
    #[test]
    fn each_due_time_starts_one_run_and_the_next_is_in_the_future(
        steps in prop::collection::vec(0i64..3 * DAY, 1..8),
    ) {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()
            .map_err(|e| TestCaseError::fail(e.to_string()))?;
        rt.block_on(async {
            let r = rig("inv-timer").await;
            let (mut now, mut started) = (MON_8, 0usize);
            for d in steps {
                let before = r.db.job(KIND, r.flow).await.unwrap().and_then(|j| j.next_ms);
                now += d;
                r.clock.set(now);
                r.timer.tick().await.unwrap();
                let due = before.is_some_and(|t| t <= now);
                started += usize::from(due);
                prop_assert_eq!(r.runs().await.len(), started, "now {} next was {:?}", now, before);
                let after = r.db.job(KIND, r.flow).await.unwrap().and_then(|j| j.next_ms);
                prop_assert!(after.is_some_and(|t| t > now), "next {:?} not after {}", after, now);
            }
            Ok(())
        })?;
    }
}
