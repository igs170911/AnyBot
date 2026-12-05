//! What happens when a scheduled time comes: missed times are noted, one run
//! starts (or the cut-off one goes on), and how runs end feeds the failures
//! in a row and 「沒有變化」 (FR-sch-5, 8, 10, 17, 18).

use anybot_core::{Lang, render_coded};
use anybot_store::{Db, FlowRun, Job, NewEvent};
use serde_json::json;

use super::{KIND, LATE, Timer, schedule_event};
use crate::engine::{By, Flows};
use crate::error::Error;
use crate::graph::{Graph, Judge, Kind, NodeId};
use crate::schedule::Missed;
use crate::words;

/// Most missed times listed in one `flow.missed` event (all are counted).
const KEEP_MISSED: usize = 1000;
/// How far back the last scheduled run is looked for.
const LOOK_BACK: u32 = 50;

fn coded(code: &str, params: &serde_json::Value) -> String {
    format!("@i18n:{}", json!({ "code": code, "params": params }))
}

fn scheduled(r: &FlowRun) -> bool {
    matches!(r.by.as_str(), "schedule" | "catchup")
}

/// The Bots a workflow's cards use.
fn bots_of(g: &Graph) -> Vec<i64> {
    g.nodes
        .iter()
        .filter_map(|n| match &n.kind {
            Kind::Bot { bot, .. }
            | Kind::Check {
                judge: Judge::Bot { bot },
                ..
            }
            | Kind::Output { bot: Some(bot), .. } => Some(*bot),
            _ => None,
        })
        .collect()
}

/// The last run the schedule started (not one the person started).
async fn last_scheduled(db: &Db, flow: i64, before: Option<i64>) -> Result<Option<FlowRun>, Error> {
    let runs = db.flow_runs(flow, before, LOOK_BACK).await?;
    Ok(runs.into_iter().find(scheduled))
}

impl Timer {
    /// Start what is due now; the earliest next time of the jobs not paused.
    pub async fn tick(&self) -> Result<Option<i64>, Error> {
        let now = self.clock.now_ms();
        let mut earliest: Option<i64> = None;
        for job in self.db().jobs(KIND).await? {
            if job.paused_ms.is_some() {
                continue;
            }
            let next = match job.next_ms {
                Some(t) if t <= now => self.came(&job, now).await?,
                other => other,
            };
            if let Some(t) = next {
                earliest = Some(earliest.map_or(t, |e| e.min(t)));
            }
        }
        Ok(earliest)
    }

    /// Job `job`'s time came; its next time.
    async fn came(&self, job: &Job, now: i64) -> Result<Option<i64>, Error> {
        let flow = job.ref_id;
        let Ok((_, g)) = self.flows.graph(flow).await else {
            self.db().drop_job(KIND, flow).await?;
            return Ok(None);
        };
        let Some((rule, missed)) = g.schedule() else {
            self.db().drop_job(KIND, flow).await?;
            return Ok(None);
        };
        let zone = self.clock.zone();
        let from = job.next_ms.unwrap_or(now) - 1;
        let mut times = rule.times(zone, job.anchor_ms, from, now, KEEP_MISSED + 1);
        let on_time = times.last.is_some_and(|t| now - t <= LATE);
        if on_time {
            times.count -= 1;
            if times.kept.len() > times.count {
                times.kept.pop();
            }
        }
        times.kept.truncate(KEEP_MISSED);
        if times.count > 0 {
            let body = json!({ "flow_id": flow, "times": times.kept, "count": times.count });
            self.db()
                .append(NewEvent::new("flow.missed", "flow", body.to_string()))
                .await?;
        }
        let next = rule.next(zone, job.anchor_ms, now);
        self.db().job_came(KIND, flow, now, next).await?;
        if on_time {
            self.fire(flow, &g, By::Schedule).await?;
        } else if missed == Missed::Once && times.count > 0 {
            self.fire(flow, &g, By::Catchup).await?;
        }
        Ok(next)
    }

    /// Start one scheduled run: paused instead if a Bot is gone; the run a
    /// restart cut off goes on instead (FR-sch-18); the last failure's
    /// reason goes along (FR-sch-5).
    async fn fire(&self, flow: i64, g: &Graph, by: By) -> Result<(), Error> {
        for bot in bots_of(g) {
            let alive = self.db().get_bot(bot).await?;
            if !alive.is_some_and(|b| b.kind == "bot" && b.deleted_ms.is_none()) {
                let why = coded("flow_bot_gone", &json!({}));
                let ev = schedule_event(flow, true, &why);
                self.db().pause_job(KIND, flow, &why, ev).await?;
                return Ok(());
            }
        }
        let last = last_scheduled(self.db(), flow, None).await?;
        let input = match &last {
            Some(r) if r.state == "interrupted" => {
                return match self.flows.resume(r.id).await {
                    Ok(()) | Err(Error::AlreadyRunning) => Ok(()),
                    Err(e) => Err(e),
                };
            }
            Some(r) if r.state == "failed" => words::last_failed(&render_coded(Lang::ZhTw, &r.why)),
            _ => String::new(),
        };
        match self.flows.run(flow, by, &input).await {
            Ok(_) | Err(Error::QueueFull | Error::NoSteps) => Ok(()),
            Err(e) => Err(e),
        }
    }
}

/// A run's driver ended: a scheduled run that failed adds to the failures
/// in a row and pauses at two; one that was done clears them; stopped,
/// interrupted and the person's own runs do not count (FR-sch-10, 12).
pub(crate) async fn run_ended(flows: &Flows, run: i64) {
    let db = flows.db();
    let Ok(Some(r)) = db.flow_run(run).await else {
        return;
    };
    if !scheduled(&r) || !matches!(r.state.as_str(), "done" | "failed") {
        return;
    }
    let failed = r.state == "failed";
    let Ok(fails) = db.job_ended(KIND, r.flow_id, failed).await else {
        return;
    };
    if failed && fails >= 2 {
        let name = db
            .get_flow(r.flow_id)
            .await
            .ok()
            .flatten()
            .map(|f| f.name)
            .unwrap_or_default();
        let why = coded(
            "flow_failed_twice",
            &json!({ "name": name, "n": fails, "why": r.why }),
        );
        let _ = db
            .pause_job(KIND, r.flow_id, &why, schedule_event(r.flow_id, true, &why))
            .await;
    }
}

/// The answer of a run: what its done cards with no line out handed on.
async fn answer(db: &Db, run: i64, g: &Graph) -> Result<String, Error> {
    let ends: Vec<NodeId> = g
        .nodes
        .iter()
        .map(|n| n.id)
        .filter(|id| !g.edges.iter().any(|e| e.from == *id))
        .collect();
    let steps = db.flow_steps(run).await?;
    let parts: Vec<String> = steps
        .into_iter()
        .filter(|s| s.state == "done" && ends.contains(&u64::try_from(s.node).unwrap_or(0)))
        .map(|s| s.output)
        .collect();
    Ok(parts.join("\n\n"))
}

/// Whether a scheduled run that is done answered the same as the last
/// scheduled run that was done, dates and times aside (FR-sch-17).
pub(crate) async fn unchanged(db: &Db, run: i64, g: &Graph) -> bool {
    let Ok(Some(r)) = db.flow_run(run).await else {
        return false;
    };
    if !scheduled(&r) {
        return false;
    }
    let Ok(runs) = db.flow_runs(r.flow_id, Some(run), LOOK_BACK).await else {
        return false;
    };
    let Some(before) = runs.into_iter().find(|p| scheduled(p) && p.state == "done") else {
        return false;
    };
    match (answer(db, run, g).await, answer(db, before.id, g).await) {
        (Ok(a), Ok(b)) => {
            !a.trim().is_empty() && words::without_dates(&a) == words::without_dates(&b)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bots_a_workflow_uses_are_found_on_every_kind_of_card() {
        let g: Graph = serde_json::from_value(json!({ "nodes": [
            { "id": 1, "type": "trigger" },
            { "id": 2, "type": "bot", "bot": 4 },
            { "id": 3, "type": "check", "judge": { "by": "bot", "bot": 5 } },
            { "id": 4, "type": "output", "bot": 6 },
            { "id": 5, "type": "output" }
        ]}))
        .unwrap();
        assert_eq!(bots_of(&g), [4, 5, 6]);
        assert!(coded("x", &json!({})).starts_with("@i18n:"));
    }
}
