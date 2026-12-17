//! Driving one run: start every card that can start, all at once, wait for
//! one to end, and work out again — until nothing is left (FR-wf-12, 16).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[cfg(test)]
#[path = "drive_tests.rs"]
mod tests;

use serde_json::{Value, json};
use tokio::task::JoinSet;

use super::plan::{Seen, input, plan};
use super::record::{coded, run_event, run_state, seen, step as step_event};
use super::step::{Card, Done};
use super::{Flows, Live};
use crate::error::Error;
use crate::graph::{Graph, Kind, NodeId, Port};
use crate::hands::Fail;

type Ended = (NodeId, Result<Done, Fail>);

/// The picture and name a run uses: the version kept when it started.
async fn version_of(flows: &Flows, run: i64) -> Result<(i64, String, Graph), Error> {
    let r = flows.db().flow_run(run).await?.ok_or(Error::NoRun)?;
    let v = match r.version_id {
        Some(id) => flows.db().get_flow_version(id).await?,
        None => None,
    };
    let v = v.ok_or(Error::NoRun)?;
    Ok((r.flow_id, v.name, serde_json::from_str(&v.graph)?))
}

/// The Bot of the latest done Bot card (who keeps an output's file).
fn last_bot(g: &Graph, seen: &BTreeMap<NodeId, Seen>) -> Option<i64> {
    g.order()
        .into_iter()
        .rev()
        .find_map(|n| match g.node(n).map(|n| &n.kind) {
            Some(Kind::Bot { bot, .. }) if seen.get(&n).is_some_and(|s| s.state == "done") => {
                Some(*bot)
            }
            _ => None,
        })
}

fn ended_fields(done: &Done) -> Value {
    let mut b = json!({ "output": done.output, "files": done.files });
    if let Some(p) = done.port {
        b["port"] = json!(if p == Port::Yes { "yes" } else { "no" });
    }
    if let Some(t) = done.thread {
        b["thread_id"] = json!(t);
    }
    if let Some(why) = done.stop.as_ref().or(done.reason.as_ref()) {
        b["why"] = json!(why);
    }
    b
}

struct Run {
    flows: Flows,
    id: i64,
    flow: i64,
    name: String,
    graph: Arc<Graph>,
    order: Vec<NodeId>,
    busy: BTreeSet<NodeId>,
    tasks: JoinSet<Ended>,
}

impl Run {
    /// Start card `node`: a card waiting for the person only waits.
    async fn launch(&mut self, node: NodeId, seen: &BTreeMap<NodeId, Seen>) -> Result<(), Error> {
        let Some(n) = self.graph.node(node).cloned() else {
            return Ok(());
        };
        let (text, files) = input(&self.graph, seen, node);
        let db = self.flows.db().clone();
        if matches!(n.kind, Kind::Approve { .. }) {
            let b = json!({ "output": text, "files": files });
            step_event(&db, self.id, node, "waiting", b).await?;
            return Ok(());
        }
        step_event(&db, self.id, node, "running", json!({})).await?;
        let card = Card {
            hands: self.flows.inner.hands.clone(),
            log: Some((db, self.id)),
            graph: self.graph.clone(),
            step: self.order.iter().position(|o| *o == node).unwrap_or(0),
            node: n,
            flow: self.name.clone(),
            flow_id: self.flow,
            input: text,
            files,
            thread: seen.get(&node).and_then(|s| s.thread_id),
            last_bot: last_bot(&self.graph, seen),
        };
        self.busy.insert(node);
        self.tasks.spawn(async move { (node, card.run().await) });
        Ok(())
    }

    async fn settle(&mut self, got: Ended) -> Result<(), Error> {
        let (node, res) = got;
        self.busy.remove(&node);
        let db = self.flows.db();
        match res {
            Ok(done) => {
                let state = if done.stop.is_some() {
                    "stopped"
                } else {
                    "done"
                };
                step_event(db, self.id, node, state, ended_fields(&done)).await?;
            }
            Err(Fail(why)) => {
                step_event(db, self.id, node, "failed", json!({ "why": why })).await?;
            }
        }
        Ok(())
    }

    /// The person stopped it: the Bots underway stop too.
    async fn halt(&mut self) -> Result<(), Error> {
        let seen = seen(self.flows.db(), self.id).await?;
        self.tasks.abort_all();
        for node in std::mem::take(&mut self.busy) {
            if let Some(t) = seen.get(&node).and_then(|s| s.thread_id) {
                self.flows.inner.hands.stop_bot(t);
            }
            step_event(self.flows.db(), self.id, node, "stopped", json!({})).await?;
        }
        let why = coded("flow_stopped", &json!({}));
        Ok(run_state(self.flows.db(), self.id, self.flow, "stopped", Some(&why)).await?)
    }

    /// Nothing is underway: the run is over, or waits for the person.
    async fn finish(&self, failed: bool, waiting: bool) -> Result<(), Error> {
        let db = self.flows.db();
        if failed {
            let why = db
                .flow_steps(self.id)
                .await?
                .into_iter()
                .find(|s| s.state == "failed")
                .map(|s| s.why)
                .unwrap_or_default();
            return Ok(run_state(db, self.id, self.flow, "failed", Some(&why)).await?);
        }
        if waiting {
            return Ok(run_state(db, self.id, self.flow, "waiting", None).await?);
        }
        // A condition said no with nothing on its 「否」: the run stops there
        // with the reason, which is not a failure (FR-wf-7).
        let steps = db.flow_steps(self.id).await?;
        if let Some(s) = steps.iter().find(|s| s.state == "stopped") {
            return Ok(run_state(db, self.id, self.flow, "stopped", Some(&s.why)).await?);
        }
        let mut b = json!({ "run_id": self.id, "flow_id": self.flow, "state": "done" });
        if crate::timer::unchanged(db, self.id, &self.graph).await {
            b["unchanged"] = json!(true);
        }
        run_event(db, b).await?;
        Ok(())
    }

    async fn go(&mut self, live: &Live) -> Result<(), Error> {
        let mut stop = live.stop.subscribe();
        loop {
            if *stop.borrow() {
                return self.halt().await;
            }
            let seen = seen(self.flows.db(), self.id).await?;
            let p = plan(&self.graph, &seen, &self.busy);
            for n in &p.skip {
                step_event(self.flows.db(), self.id, *n, "skipped", json!({})).await?;
            }
            if !p.skip.is_empty() {
                continue;
            }
            if !p.failed && !p.ready.is_empty() {
                for n in p.ready {
                    self.launch(n, &seen).await?;
                }
                continue;
            }
            if self.busy.is_empty() {
                return self.finish(p.failed, p.waiting).await;
            }
            tokio::select! {
                Some(got) = self.tasks.join_next() => match got {
                    Ok(e) => self.settle(e).await?,
                    Err(e) => return Err(Error::Failed(e.to_string())),
                },
                () = live.poke.notified() => {}
                _ = stop.changed() => {}
            }
        }
    }
}

/// Drive run `id` until it is over or waits for the person.
pub(super) async fn drive(flows: Flows, id: i64, live: Live) {
    let mut flow = 0;
    let res = async {
        let (f, name, graph) = version_of(&flows, id).await?;
        flow = f;
        let order = graph.order();
        let mut run = Run {
            flows: flows.clone(),
            id,
            flow: f,
            name,
            graph: Arc::new(graph),
            order,
            busy: BTreeSet::new(),
            tasks: JoinSet::new(),
        };
        run.go(&live).await
    }
    .await;
    if let Err(e) = res {
        let why = coded("flow_engine_error", &json!({ "why": e.to_string() }));
        let _ = run_state(flows.db(), id, flow, "failed", Some(&why)).await;
    }
    flows.ended(id, flow).await;
}

impl Flows {
    /// Try one Bot, model or condition card on its own, with what the cards
    /// before it handed on the last time (FR-wf-10). Not a run: nothing is
    /// written to the run log.
    pub async fn try_card(&self, flow: i64, node: NodeId) -> Result<(String, Option<i64>), Error> {
        let (name, graph) = self.graph(flow).await?;
        let n = graph.node(node).cloned().ok_or(Error::NoRun)?;
        if !matches!(
            n.kind,
            Kind::Bot { .. } | Kind::Model { .. } | Kind::Check { .. }
        ) {
            return Err(Error::CannotTry);
        }
        let mut texts = Vec::new();
        for e in graph.lines_into(node) {
            let from = i64::try_from(e.from).unwrap_or(0);
            if let Some(s) = self.db().last_flow_step(flow, from).await? {
                texts.push(s.output);
            }
        }
        let card = Card {
            hands: self.inner.hands.clone(),
            log: None,
            step: graph.order().iter().position(|o| *o == node).unwrap_or(0),
            graph: Arc::new(graph),
            node: n,
            flow: name,
            flow_id: flow,
            input: texts.join("\n\n"),
            files: Vec::new(),
            thread: None,
            last_bot: None,
        };
        match card.run().await {
            Ok(d) => Ok((d.output, d.thread)),
            Err(Fail(why)) => Err(Error::Failed(why)),
        }
    }
}
