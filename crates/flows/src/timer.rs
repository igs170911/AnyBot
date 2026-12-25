//! The timer: keeps one row of the background job table per scheduled
//! workflow and starts a run through the engine when its time comes
//! (FR-sch-4, 8 to 10); pausing and going on (FR-sch-9).

mod after;
mod clock;
mod due;
mod other;
#[cfg(test)]
mod tests;
mod watch;
#[cfg(test)]
mod watch_tests;

use std::sync::Arc;

use anybot_core::Zone;
use anybot_store::{Db, Job, NewEvent};
use serde_json::json;
use tokio::sync::Notify;

pub(crate) use after::run_ended;
#[cfg(test)]
pub(crate) use clock::fake;
pub use clock::{Clock, SystemClock};
pub(crate) use due::unchanged;
pub use other::OtherJob;

use crate::engine::Flows;
use crate::error::Error;
use crate::graph::Graph;
use crate::schedule::Rule;

/// The job table's kind for a scheduled workflow.
pub const KIND: &str = "flow";
/// The event a changed setting writes (the other jobs' rules may follow one).
const SETTING_CHANGED: &str = "setting.changed";
/// Longest the timer sleeps with nothing due.
const IDLE: i64 = 3_600_000;

/// The timer of scheduled workflows.
#[derive(Clone)]
pub struct Timer {
    flows: Flows,
    clock: Arc<dyn Clock>,
    poke: Arc<Notify>,
    others: other::Others,
}

impl std::fmt::Debug for Timer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Timer")
    }
}

fn schedule_event(flow: i64, paused: bool, why: &str) -> NewEvent {
    let mut b = json!({ "flow_id": flow, "paused": paused });
    if !why.is_empty() {
        b["why"] = json!(why);
    }
    NewEvent::new("flow.schedule", "flow", b.to_string())
}

/// Let the paused `job` go on, its next time counted from `now`.
async fn go_on(flows: &Flows, job: &Job, now: i64) -> Result<(), Error> {
    let (_, g) = flows.graph(job.ref_id).await?;
    let zone = anybot_tools::zone(flows.db()).await;
    let next = g.timed().and_then(|r| r.next(zone, job.anchor_ms, now));
    let ev = schedule_event(job.ref_id, false, "");
    flows.db().resume_job(KIND, job.ref_id, next, ev).await?;
    Ok(())
}

impl Timer {
    /// A timer starting runs on `flows`, reading `clock`.
    pub fn new(flows: Flows, clock: Arc<dyn Clock>) -> Self {
        Self {
            flows,
            clock,
            poke: Arc::new(Notify::new()),
            others: Arc::default(),
        }
    }

    fn db(&self) -> &Db {
        self.flows.db()
    }

    /// The time zone clock times are read in: the setting's (FR-set-14).
    async fn zone(&self) -> Zone {
        anybot_tools::zone(self.db()).await
    }

    /// The time zone changed (FR-set-14): every job that is not paused gets
    /// its next time worked out again, counted from where it was anchored.
    async fn rezone(&self) -> Result<(), Error> {
        let zone = self.zone().await;
        let now = self.clock.now_ms();
        let kinds = std::iter::once(KIND).chain(self.others.iter().map(|(k, _)| *k));
        for kind in kinds {
            for j in self.db().jobs(kind).await? {
                let Ok(rule) = serde_json::from_str::<Rule>(&j.rule) else {
                    continue;
                };
                if j.paused_ms.is_none() {
                    let next = rule.next(zone, j.anchor_ms, now);
                    self.db()
                        .set_job(kind, j.ref_id, &j.rule, j.anchor_ms, next)
                        .await?;
                }
            }
        }
        self.poke.notify_one();
        Ok(())
    }

    /// Bring the job table in line with the workflows: a new or changed rule
    /// counts from now; a workflow deleted or no longer timed loses its row.
    pub async fn sync(&self) -> Result<(), Error> {
        let now = self.clock.now_ms();
        let zone = self.zone().await;
        let jobs = self.db().jobs(KIND).await?;
        let mut kept = Vec::new();
        for f in self.db().list_flows().await? {
            let Ok(g) = serde_json::from_str::<Graph>(&f.graph) else {
                continue;
            };
            let Some(rule) = g.timed() else {
                continue;
            };
            kept.push(f.id);
            let text = serde_json::to_string(rule)?;
            if self.new_page(f.id, &g).await? {
                // a new page is looked at right away: later looks compare with it
                self.db().set_job(KIND, f.id, &text, now, Some(now)).await?;
                continue;
            }
            if jobs.iter().any(|j| j.ref_id == f.id && j.rule == text) {
                continue;
            }
            let next = rule.next(zone, now, now);
            self.db().set_job(KIND, f.id, &text, now, next).await?;
        }
        for j in jobs.iter().filter(|j| !kept.contains(&j.ref_id)) {
            self.db().drop_job(KIND, j.ref_id).await?;
        }
        Ok(())
    }

    /// Pause a scheduled workflow (FR-sch-9).
    pub async fn pause(&self, flow: i64) -> Result<(), Error> {
        self.sync().await?;
        if self.db().job(KIND, flow).await?.is_none() {
            return Err(Error::NotScheduled);
        }
        self.db()
            .pause_job(KIND, flow, "", schedule_event(flow, true, ""))
            .await?;
        Ok(())
    }

    /// Go on with a paused one: counted again from now, the times while it
    /// was paused are not made up (FR-sch-9).
    pub async fn resume(&self, flow: i64) -> Result<(), Error> {
        self.sync().await?;
        let Some(job) = self.db().job(KIND, flow).await? else {
            return Err(Error::NotScheduled);
        };
        go_on(&self.flows, &job, self.clock.now_ms()).await?;
        self.poke.notify_one();
        Ok(())
    }

    /// Whether a `flow.changed`, and whether a `setting.changed`, came since
    /// `seen` (moved on to the newest).
    async fn changes(&self, seen: &mut u64) -> (bool, bool) {
        let (mut changed, mut settings) = (false, false);
        while let Ok(events) = self.db().read_since(*seen, 500).await {
            let Some(last) = events.last() else {
                break;
            };
            *seen = last.seq;
            changed |= events.iter().any(|e| e.data.kind == "flow.changed");
            settings |= events.iter().any(|e| e.data.kind == SETTING_CHANGED);
        }
        (changed, settings)
    }

    /// Run the timer until AnyBot stops.
    pub fn spawn(self) {
        tokio::spawn(async move {
            let mut events = self.db().subscribe();
            let mut seen = self.db().tail_seq().await.unwrap_or(0);
            let mut zone = self.zone().await;
            if let Err(e) = self.sync().await {
                eprintln!("timer sync failed: {e}");
            }
            if let Err(e) = self.sync_others().await {
                eprintln!("timer sync failed: {e}");
            }
            loop {
                let next = match self.tick().await {
                    Ok(n) => n,
                    Err(e) => {
                        eprintln!("timer tick failed: {e}");
                        None
                    }
                };
                let wake = next.unwrap_or(self.clock.now_ms() + IDLE);
                tokio::select! {
                    () = self.clock.sleep_until(wake) => {}
                    () = self.poke.notified() => {}
                    got = events.recv() => {
                        if matches!(got, Err(tokio::sync::broadcast::error::RecvError::Closed)) {
                            return;
                        }
                        let (flows, settings) = self.changes(&mut seen).await;
                        if flows && let Err(e) = self.sync().await {
                            eprintln!("timer sync failed: {e}");
                        }
                        if settings && let Err(e) = self.sync_others().await {
                            eprintln!("timer sync failed: {e}");
                        }
                        let now_in = if settings { self.zone().await } else { zone };
                        if now_in != zone {
                            zone = now_in;
                            if let Err(e) = self.rezone().await {
                                eprintln!("timer rezone failed: {e}");
                            }
                        }
                    }
                }
            }
        });
    }
}
