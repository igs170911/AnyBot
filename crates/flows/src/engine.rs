//! The engine: starts runs, keeps one going per workflow (the rest wait in
//! line), and answers stop, continue and go-on-after-a-restart
//! (FR-wf-8, 10, 15 to 18).

mod drive;
#[cfg(test)]
mod perf_tests;
mod plan;
mod record;
#[cfg(test)]
mod resume_tests;
#[cfg(test)]
mod review_tests;
mod step;
#[cfg(test)]
pub(crate) mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anybot_store::{Db, FlowRun};
use serde_json::json;
use tokio::sync::{Notify, watch};

use crate::error::Error;
use crate::graph::{Graph, NodeId};
use crate::hands::Hands;
use record::{coded, run_event, run_state, step as step_event};

/// Most runs waiting in line per workflow (FR-wf-15).
pub const QUEUE_MAX: usize = 10;

/// Who started a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// The person pressed run.
    Manual,
    /// A Bot asked for it (the workflow tool).
    Bot(i64),
    /// Its schedule came round.
    Schedule,
    /// Its webhook was called.
    Webhook,
    /// The page it watches changed.
    Watch,
}

impl By {
    fn text(self) -> String {
        match self {
            Self::Manual => "manual".into(),
            Self::Bot(id) => format!("bot:{id}"),
            Self::Schedule => "schedule".into(),
            Self::Webhook => "webhook".into(),
            Self::Watch => "watch".into(),
        }
    }

    /// Whether it waits in line when a run is going (FR-wf-15).
    fn waits(self) -> bool {
        matches!(self, Self::Schedule | Self::Webhook | Self::Watch)
    }
}

/// A run being driven now.
#[derive(Clone)]
struct Live {
    stop: watch::Sender<bool>,
    poke: Arc<Notify>,
}

struct Inner {
    db: Db,
    hands: Arc<dyn Hands>,
    live: Mutex<HashMap<i64, Live>>,
    /// Held while deciding what runs, so two runs of one workflow never start.
    gate: tokio::sync::Mutex<()>,
}

/// The workflow engine.
#[derive(Clone)]
pub struct Flows {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for Flows {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Flows")
    }
}

fn running(r: &FlowRun) -> bool {
    matches!(r.state.as_str(), "running" | "waiting")
}

impl Flows {
    /// An engine on `db` that reaches Bots and models through `hands`.
    pub fn new(db: Db, hands: Arc<dyn Hands>) -> Self {
        let inner = Inner {
            db,
            hands,
            live: Mutex::new(HashMap::new()),
            gate: tokio::sync::Mutex::new(()),
        };
        Self {
            inner: Arc::new(inner),
        }
    }

    pub(crate) fn db(&self) -> &Db {
        &self.inner.db
    }

    pub(crate) fn hands(&self) -> &dyn Hands {
        self.inner.hands.as_ref()
    }

    fn live(&self) -> std::sync::MutexGuard<'_, HashMap<i64, Live>> {
        self.inner
            .live
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether run `run`'s driver has not finished yet, the bookkeeping after
    /// it ended included (tests wait on this instead of guessing).
    #[cfg(test)]
    pub(crate) fn driving(&self, run: i64) -> bool {
        self.live().contains_key(&run)
    }

    async fn runs_of(&self, flow: i64) -> Result<Vec<FlowRun>, Error> {
        let all = self.db().unfinished_flow_runs().await?;
        Ok(all.into_iter().filter(|r| r.flow_id == flow).collect())
    }

    /// The picture of a stored workflow.
    pub async fn graph(&self, flow: i64) -> Result<(String, Graph), Error> {
        let f = self.db().get_flow(flow).await?.ok_or(Error::NoFlow)?;
        Ok((f.name, serde_json::from_str(&f.graph)?))
    }

    /// Start a run, or put it in line behind the one going (FR-wf-15).
    /// Returns the run's id.
    pub async fn run(&self, flow: i64, by: By, input: &str) -> Result<i64, Error> {
        let _g = self.inner.gate.lock().await;
        let (_, graph) = self.graph(flow).await?;
        if !graph.has_steps() {
            return Err(Error::NoSteps);
        }
        let runs = self.runs_of(flow).await?;
        if !runs.iter().any(running) {
            return self.start(flow, by, input).await;
        }
        if !by.waits() {
            return Err(Error::AlreadyRunning);
        }
        let mut body = json!({ "flow_id": flow, "by": by.text(), "input": input });
        if runs.iter().filter(|r| r.state == "queued").count() >= QUEUE_MAX {
            body["state"] = json!("refused");
            run_event(self.db(), body).await?;
            return Err(Error::QueueFull);
        }
        body["state"] = json!("queued");
        Ok(run_event(self.db(), body).await?)
    }

    /// A new run, running now on the version kept for it (FR-wf-18, 24).
    async fn start(&self, flow: i64, by: By, input: &str) -> Result<i64, Error> {
        let version = self.db().keep_flow_version(flow, "run").await?;
        let body = json!({ "flow_id": flow, "state": "running", "by": by.text(),
                           "version_id": version, "input": input });
        let run = run_event(self.db(), body).await?;
        self.begin(run, input).await?;
        Ok(run)
    }

    /// The trigger is done at once; then the run is driven.
    async fn begin(&self, run: i64, input: &str) -> Result<(), Error> {
        let Some(r) = self.db().flow_run(run).await? else {
            return Err(Error::NoRun);
        };
        let Some(v) = r.version_id else {
            return Err(Error::NoRun);
        };
        let g: Graph = match self.db().get_flow_version(v).await? {
            Some(v) => serde_json::from_str(&v.graph)?,
            None => return Err(Error::NoRun),
        };
        if let Some(t) = g.trigger() {
            step_event(self.db(), run, t.id, "done", json!({ "output": input })).await?;
        }
        self.spawn(run);
        Ok(())
    }

    fn spawn(&self, run: i64) {
        let live = Live {
            stop: watch::channel(false).0,
            poke: Arc::new(Notify::new()),
        };
        self.live().insert(run, live.clone());
        tokio::spawn(drive::drive(self.clone(), run, live));
    }

    /// A run's driver ended: count it for its schedule, then start the next
    /// one in line of its workflow.
    async fn ended(&self, run: i64, flow: i64) {
        crate::timer::run_ended(self, run).await;
        let _g = self.inner.gate.lock().await;
        let live = self.live().remove(&run);
        if let Some(l) = live
            && matches!(self.heard_late(run, &l).await, Ok(true))
        {
            return;
        }
        let Ok(runs) = self.runs_of(flow).await else {
            return;
        };
        if runs.iter().any(running) {
            return;
        }
        if let Some(next) = runs.iter().find(|r| r.state == "queued") {
            let _ = self.start_queued(next).await;
        }
    }

    /// A go-on or a stop said after the driver last listened: do it now. True when the run goes on.
    async fn heard_late(&self, run: i64, live: &Live) -> Result<bool, Error> {
        // a poke nobody waited for is kept, and ready at once
        let poked = tokio::time::timeout(Duration::ZERO, live.poke.notified()).await;
        let Some(r) = self.db().flow_run(run).await? else {
            return Ok(false);
        };
        if poked.is_err() || r.state != "waiting" {
            return Ok(false);
        }
        if *live.stop.borrow() {
            self.stop_idle(&r).await?;
            return Ok(false);
        }
        run_state(self.db(), run, r.flow_id, "running", None).await?;
        self.spawn(run);
        Ok(true)
    }

    async fn start_queued(&self, r: &FlowRun) -> Result<(), Error> {
        let Some(version) = self.db().keep_flow_version(r.flow_id, "run").await? else {
            let why = coded("flow_gone", &json!({}));
            run_state(self.db(), r.id, r.flow_id, "failed", Some(&why)).await?;
            return Ok(());
        };
        let body = json!({ "run_id": r.id, "flow_id": r.flow_id, "state": "running",
                           "version_id": version });
        run_event(self.db(), body).await?;
        self.begin(r.id, &r.input).await
    }

    /// Stop a run (FR-wf-16); the runs waiting in line behind it go too.
    pub async fn stop(&self, run: i64) -> Result<(), Error> {
        let _g = self.inner.gate.lock().await;
        let r = self.db().flow_run(run).await?.ok_or(Error::NoRun)?;
        let why = coded("flow_stopped", &json!({}));
        if r.state == "queued" {
            return Ok(run_state(self.db(), run, r.flow_id, "stopped", Some(&why)).await?);
        }
        if r.ended_ms.is_some() {
            return Ok(());
        }
        for q in self.runs_of(r.flow_id).await? {
            if q.state == "queued" {
                run_state(self.db(), q.id, q.flow_id, "stopped", Some(&why)).await?;
            }
        }
        let live = self.live().get(&run).cloned();
        if let Some(l) = live {
            l.stop.send_replace(true);
            l.poke.notify_one();
            return Ok(());
        }
        self.stop_idle(&r).await
    }

    /// Stop a run nothing drives: it waits for the person, or a restart cut it off.
    async fn stop_idle(&self, r: &FlowRun) -> Result<(), Error> {
        for (node, s) in record::seen(self.db(), r.id).await? {
            if !matches!(s.state.as_str(), "running" | "waiting" | "interrupted") {
                continue;
            }
            if let Some(t) = s.thread_id {
                self.inner.hands.stop_bot(t);
            }
            step_event(self.db(), r.id, node, "stopped", json!({})).await?;
        }
        let why = coded("flow_stopped", &json!({}));
        Ok(run_state(self.db(), r.id, r.flow_id, "stopped", Some(&why)).await?)
    }

    /// The person said go on at a card waiting for them (FR-wf-8); `node`
    /// picks which when several wait (else the lowest numbered).
    pub async fn go_on(&self, run: i64, node: Option<NodeId>) -> Result<(), Error> {
        let _g = self.inner.gate.lock().await;
        let r = self.db().flow_run(run).await?.ok_or(Error::NoRun)?;
        let seen = record::seen(self.db(), run).await?;
        let Some(at) = seen
            .iter()
            .filter(|(n, s)| s.state == "waiting" && node.is_none_or(|w| w == **n))
            .map(|(n, _)| *n)
            .next()
        else {
            return Err(Error::Wrong(r.state));
        };
        step_event(self.db(), run, at, "done", json!({})).await?;
        let live = self.live().get(&run).cloned();
        match live {
            Some(l) => l.poke.notify_one(),
            None => {
                run_state(self.db(), run, r.flow_id, "running", None).await?;
                self.spawn(run);
            }
        }
        Ok(())
    }

    /// Go on with a run a restart cut off (FR-wf-17): the cards already done
    /// are not done again.
    pub async fn resume(&self, run: i64) -> Result<(), Error> {
        let _g = self.inner.gate.lock().await;
        let r = self.db().flow_run(run).await?.ok_or(Error::NoRun)?;
        if r.state != "interrupted" {
            return Err(Error::Wrong(r.state));
        }
        if self.runs_of(r.flow_id).await?.iter().any(running) {
            return Err(Error::AlreadyRunning);
        }
        run_state(self.db(), run, r.flow_id, "running", Some("")).await?;
        self.spawn(run);
        Ok(())
    }

    /// When AnyBot starts: runs that were going are marked interrupted, and
    /// so are their cards that were underway; those waiting for the person
    /// keep waiting; runs in line start where nothing is going (FR-wf-17).
    pub async fn boot(&self) -> Result<(), Error> {
        let _g = self.inner.gate.lock().await;
        let why = coded("flow_interrupted", &json!({}));
        let runs = self.db().unfinished_flow_runs().await?;
        for r in runs.iter().filter(|r| r.state == "running") {
            for (node, s) in record::seen(self.db(), r.id).await? {
                if s.state == "running" {
                    step_event(self.db(), r.id, node, "interrupted", json!({})).await?;
                }
            }
            run_state(self.db(), r.id, r.flow_id, "interrupted", Some(&why)).await?;
        }
        let mut started = Vec::new();
        for r in runs.iter().filter(|r| r.state == "queued") {
            let busy = runs
                .iter()
                .any(|o| o.flow_id == r.flow_id && o.state == "waiting");
            if busy || started.contains(&r.flow_id) {
                continue;
            }
            started.push(r.flow_id);
            self.start_queued(r).await?;
        }
        Ok(())
    }
}
