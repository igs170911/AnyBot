//! Other kinds of background jobs on the same timer and job table (ARCH-8),
//! such as the daily backup: each says the rule it wants now and what to do
//! when its time comes. One row each, `ref_id` 0. A time missed while the
//! computer was off is made up once, like a scheduled workflow (FR-sch-8).

use std::sync::Arc;

use super::Timer;
use crate::error::Error;
use crate::hands::BoxFuture;
use crate::schedule::Rule;

/// A background job that is not a workflow.
pub trait OtherJob: Send + Sync {
    /// The rule wanted now; `None` when the job is turned off.
    fn rule(&self) -> BoxFuture<'_, Option<Rule>>;
    /// Do the job. It runs on a task of its own, so the timer goes on.
    fn run(&self) -> BoxFuture<'static, ()>;
}

/// The jobs of other kinds a timer runs, by kind.
pub(super) type Others = Arc<Vec<(&'static str, Arc<dyn OtherJob>)>>;

impl Timer {
    /// The same timer, also running `job` as the job table's `kind`.
    #[must_use]
    pub fn with_job(mut self, kind: &'static str, job: Arc<dyn OtherJob>) -> Self {
        Arc::make_mut(&mut self.others).push((kind, job));
        self
    }

    /// Bring the rows of the other kinds in line with the rules they want:
    /// a new or changed rule counts from now; one turned off loses its row.
    pub async fn sync_others(&self) -> Result<(), Error> {
        let now = self.clock.now_ms();
        let zone = self.zone().await;
        for (kind, job) in self.others.iter() {
            let row = self.db().job(kind, 0).await?;
            let Some(rule) = job.rule().await else {
                if row.is_some() {
                    self.db().drop_job(kind, 0).await?;
                }
                continue;
            };
            let text = serde_json::to_string(&rule)?;
            if row.is_some_and(|j| j.rule == text) {
                continue;
            }
            let next = rule.next(zone, now, now);
            self.db().set_job(kind, 0, &text, now, next).await?;
        }
        Ok(())
    }

    /// Start the other jobs that are due; the earliest next time among them.
    pub(super) async fn tick_others(&self, now: i64) -> Result<Option<i64>, Error> {
        let zone = self.zone().await;
        let mut earliest: Option<i64> = None;
        for (kind, job) in self.others.iter() {
            let Some(row) = self.db().job(kind, 0).await? else {
                continue;
            };
            if row.paused_ms.is_some() {
                continue;
            }
            let next = match row.next_ms {
                Some(t) if t <= now => {
                    let rule: Rule = serde_json::from_str(&row.rule)?;
                    let next = rule.next(zone, row.anchor_ms, now);
                    self.db().job_came(kind, 0, now, next).await?;
                    tokio::spawn(job.run());
                    next
                }
                other => other,
            };
            if let Some(t) = next {
                earliest = Some(earliest.map_or(t, |e| e.min(t)));
            }
        }
        Ok(earliest)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use anybot_store::Db;

    use super::*;
    use crate::engine::Flows;
    use crate::test_support::Fake;
    use crate::timer::fake::FakeClock;

    const HOUR: i64 = 3_600_000;
    /// Monday 2026-12-07 08:00 in Taipei.
    const MON_8: i64 = 1_796_601_600_000;

    #[derive(Default)]
    struct Count {
        rule: Mutex<Option<Rule>>,
        runs: Arc<AtomicUsize>,
    }

    impl OtherJob for Count {
        fn rule(&self) -> BoxFuture<'_, Option<Rule>> {
            let r = self.rule.lock().unwrap().clone();
            Box::pin(async move { r })
        }
        fn run(&self) -> BoxFuture<'static, ()> {
            let runs = self.runs.clone();
            Box::pin(async move {
                runs.fetch_add(1, Ordering::SeqCst);
            })
        }
    }

    fn at(time: &str) -> Rule {
        serde_json::from_value(serde_json::json!({ "freq": "days", "time": time })).unwrap()
    }

    async fn settle() {
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
    }

    // FR-set-22: the daily job runs at its time, a missed time once, and not when off
    #[tokio::test]
    async fn another_kind_runs_on_the_same_table() {
        let db = Db::open(&anybot_store::scratch::dir("timer-tests", "other")).unwrap();
        crate::timer::tests::taipei(&db).await;
        let flows = Flows::new(db.clone(), Arc::new(Fake::default()));
        let clock = Arc::new(FakeClock::at(MON_8));
        let job = Arc::new(Count::default());
        *job.rule.lock().unwrap() = Some(at("09:00"));
        let timer = Timer::new(flows, clock.clone()).with_job("backup", job.clone());
        timer.sync_others().await.unwrap();
        let row = db.job("backup", 0).await.unwrap().unwrap();
        assert_eq!(row.next_ms, Some(MON_8 + HOUR));
        assert_eq!(timer.tick().await.unwrap(), Some(MON_8 + HOUR));
        settle().await;
        assert_eq!(job.runs.load(Ordering::SeqCst), 0);
        // off for three days: one run when it comes back, next at tomorrow 09:00
        clock.set(MON_8 + 3 * 24 * HOUR);
        let next = timer.tick().await.unwrap();
        settle().await;
        assert_eq!(job.runs.load(Ordering::SeqCst), 1);
        assert_eq!(next, Some(MON_8 + 3 * 24 * HOUR + HOUR));
        // a new time counts from now; turned off, the row goes
        *job.rule.lock().unwrap() = Some(at("04:00"));
        timer.sync_others().await.unwrap();
        let row = db.job("backup", 0).await.unwrap().unwrap();
        assert!(row.rule.contains("04:00"));
        *job.rule.lock().unwrap() = None;
        timer.sync_others().await.unwrap();
        assert!(db.job("backup", 0).await.unwrap().is_none());
        clock.set(MON_8 + 10 * 24 * HOUR);
        timer.tick().await.unwrap();
        settle().await;
        assert_eq!(job.runs.load(Ordering::SeqCst), 1);
    }
}
