//! `workflow`: the tool a Bot makes, looks at, changes, runs, stops and
//! deletes workflows with (FR-wf-21 to 24, FR-sch-19). Every change is saved
//! like the canvas saves it, a version kept first, and its `flow.changed`
//! names the Bot, its conversation and the cards it touched (FR-wf-22).

mod describe;
mod edit;
#[cfg(test)]
mod edit_tests;
mod layout;
#[cfg(test)]
mod run_tests;
mod schema;

use std::sync::{Arc, OnceLock};

use anybot_store::{Db, Flow, FlowBy};
use anybot_tools::{BoxFuture, Tool, ToolContext, ToolOutput};
use serde_json::{Value, json};

use crate::engine::{By, Flows};
use crate::error::Error;
use crate::graph::{Graph, Kind, NodeId, On};
use anybot_core::Zone;

use crate::schedule::Rule;
use crate::timer::{Clock, SystemClock};
use crate::tool_words as w;
use edit::{Who, txt};

/// The tool. The engine is handed over with [`WorkflowTool::bind`] once it is
/// made (it needs the agent, whose toolbox holds this tool).
#[derive(Clone, Default)]
pub struct WorkflowTool {
    flows: Arc<OnceLock<Flows>>,
}

impl WorkflowTool {
    /// Give the tool the engine that runs and stops workflows.
    pub fn bind(&self, flows: Flows) {
        let _ = self.flows.set(flows);
    }
}

/// What a call did: the text for the model and what the chat shows.
struct Done {
    text: String,
    detail: Option<Value>,
}

impl From<String> for Done {
    fn from(text: String) -> Self {
        Self { text, detail: None }
    }
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// The Bots and services a card can name, and the asker's own model.
async fn who(db: &Db, me: i64) -> Result<Who, String> {
    let bots = db.list_bots(false).await.map_err(err)?;
    let providers = db.list_providers().await.map_err(err)?;
    let models = db.get_bot_models(me).await.map_err(err)?;
    Ok(Who {
        me,
        bots: bots
            .into_iter()
            .filter(|b| b.kind == "bot")
            .map(|b| (b.id, b.name))
            .collect(),
        providers: providers.into_iter().map(|p| (p.id, p.name)).collect(),
        my_model: models.into_iter().next().map(|m| (m.provider_id, m.model)),
    })
}

/// The workflow a call is about: its `id`, else the one changed last.
async fn target(db: &Db, v: &Value) -> Result<Flow, String> {
    if let Some(id) = v["id"].as_i64() {
        return db
            .get_flow(id)
            .await
            .map_err(err)?
            .ok_or_else(|| w::no_flow(id));
    }
    let all = db.list_flows().await.map_err(err)?;
    all.into_iter().next().ok_or_else(|| w::NOTHING.to_owned())
}

fn graph_of(f: &Flow) -> Result<Graph, String> {
    serde_json::from_str(&f.graph).map_err(err)
}

async fn last_state(db: &Db, flow: i64) -> Option<String> {
    let runs = db.flow_runs(flow, None, 1).await.ok()?;
    runs.into_iter().next().map(|r| r.state)
}

/// A name the canvas accepts: one line, at most 60 characters.
fn name_of(v: &Value) -> Option<String> {
    let n: String = txt(v, "name")
        .replace(['\n', '\r'], " ")
        .chars()
        .take(60)
        .collect();
    let n = n.trim().to_owned();
    (!n.is_empty()).then_some(n)
}

/// What the chat shows under the call: the workflow and whether it is a schedule.
fn detail(id: i64, g: &Graph) -> Value {
    json!({ "kind": "flow", "flow_id": id, "scheduled": g.schedule().is_some() })
}

/// Set the trigger from `schedule` or `manual_only`.
fn trigger(
    g: &mut Graph,
    v: &Value,
    touched: &mut Vec<NodeId>,
    said: &mut Vec<String>,
) -> Result<(), String> {
    let new = if v["schedule"].is_object() {
        let r: Rule = serde_json::from_value(v["schedule"].clone())
            .map_err(|e| w::bad_schedule(&e.to_string()))?;
        if let Some(p) = r.problem() {
            return Err(w::bad_schedule(&p.to_string()));
        }
        said.push(w::said::scheduled(&w::rule(&r)));
        Some(r)
    } else if v["manual_only"].as_bool() == Some(true) {
        said.push(w::said::MANUAL.to_owned());
        None
    } else {
        return Ok(());
    };
    let Some(t) = g
        .nodes
        .iter_mut()
        .find(|n| matches!(n.kind, Kind::Trigger { .. }))
    else {
        return Ok(());
    };
    if let Kind::Trigger { on, rule, .. } = &mut t.kind {
        *on = if new.is_some() {
            On::Schedule
        } else {
            On::Manual
        };
        *rule = new;
    }
    touched.push(t.id);
    Ok(())
}

/// The picture keeps the rules, and a new time rule comes round (FR-sch-3).
fn checked(g: &Graph, old: Option<&Graph>, zone: Zone) -> Result<String, String> {
    g.check().map_err(|e| w::broken(&e.to_string()))?;
    if let Some(r) = g.schedule()
        && old.and_then(Graph::schedule).is_none_or(|o| o != r)
        && r.never(zone, SystemClock.now_ms())
    {
        return Err(w::NEVER.to_owned());
    }
    serde_json::to_string(g).map_err(err)
}

fn by(ctx: &ToolContext, touched: Vec<NodeId>) -> Option<FlowBy> {
    Some(FlowBy {
        bot_id: ctx.bot_id,
        thread_id: ctx.thread_id,
        touched,
    })
}

async fn list(db: &Db) -> Result<Done, String> {
    let flows = db.list_flows().await.map_err(err)?;
    if flows.is_empty() {
        return Ok(w::NONE_YET.to_owned().into());
    }
    let mut lines = Vec::new();
    for f in &flows {
        let last = last_state(db, f.id).await;
        lines.push(describe::list_line(
            f.id,
            &f.name,
            &graph_of(f)?,
            last.as_deref(),
        ));
    }
    Ok(lines.join("\n").into())
}

async fn show(db: &Db, v: &Value, who: &Who) -> Result<Done, String> {
    let f = target(db, v).await?;
    let last = last_state(db, f.id).await;
    let g = graph_of(&f)?;
    Ok(describe::describe(f.id, &f.name, &g, who, last.as_deref()).into())
}

async fn create(v: &Value, ctx: &ToolContext, who: &Who) -> Result<Done, String> {
    let name = name_of(v).unwrap_or_else(|| w::UNTITLED.to_owned());
    let mut g = Graph::new();
    let mut touched = vec![1];
    trigger(&mut g, v, &mut touched, &mut Vec::new())?;
    edit::add_steps(&mut g, v, who, &mut touched)?;
    layout::tidy(&mut g);
    edit::add_notes(&mut g, v, who, &mut touched)?;
    let text = checked(&g, None, anybot_tools::zone(&ctx.db).await)?;
    let f = ctx
        .db
        .create_flow_by(&name, &text, by(ctx, touched))
        .await
        .map_err(err)?;
    let shown = describe::describe(f.id, &f.name, &g, who, None);
    Ok(Done {
        text: w::created(f.id, &f.name, &shown),
        detail: Some(detail(f.id, &g)),
    })
}

/// Every change of an edit call, in the old version's order.
fn changes(g: &mut Graph, v: &Value, who: &Who) -> Result<(Vec<NodeId>, Vec<String>), String> {
    let tidy = layout::is_tidy(g) || v["tidy"].as_bool() == Some(true);
    let (mut touched, mut said) = (Vec::new(), Vec::new());
    trigger(g, v, &mut touched, &mut said)?;
    edit::remove(g, v, &mut said)?;
    edit::disconnect(g, v, &mut said)?;
    edit::change(g, v, who, &mut touched, &mut said)?;
    let from = touched.len();
    edit::add_steps(g, v, who, &mut touched)?;
    if touched.len() > from {
        said.push(w::said::added(&touched[from..]));
    }
    edit::connect(g, v, &mut said)?;
    if tidy {
        layout::tidy(g);
        if v["tidy"].as_bool() == Some(true) {
            said.push(w::said::TIDIED.to_owned());
        }
    }
    let n = edit::add_notes(g, v, who, &mut touched)?;
    if n > 0 {
        said.push(w::said::notes(n));
    }
    Ok((touched, said))
}

async fn change(v: &Value, ctx: &ToolContext, who: &Who) -> Result<Done, String> {
    let f = target(&ctx.db, v).await?;
    let old = graph_of(&f)?;
    let mut g = old.clone();
    let (touched, mut said) = changes(&mut g, v, who)?;
    let name = match name_of(v) {
        Some(n) if n != f.name => {
            said.push(w::said::renamed(&n));
            n
        }
        _ => f.name.clone(),
    };
    if said.is_empty() {
        return Err(w::NOTHING_TO_CHANGE.to_owned());
    }
    let text = checked(&g, Some(&old), anybot_tools::zone(&ctx.db).await)?;
    // what it was just before the Bot changed it (FR-wf-24)
    ctx.db.keep_flow_version(f.id, "bot").await.map_err(err)?;
    let saved = ctx
        .db
        .save_flow_by(f.id, &name, &text, by(ctx, touched))
        .await
        .map_err(err)?;
    let id = saved.map_or(f.id, |s| s.id);
    let shown = describe::describe(id, &name, &g, who, None);
    Ok(Done {
        text: w::edited(id, &name, &said, &shown),
        detail: Some(detail(id, &g)),
    })
}

impl WorkflowTool {
    fn engine(&self) -> Result<&Flows, String> {
        self.flows.get().ok_or_else(|| w::NOT_READY.to_owned())
    }

    async fn run_flow(&self, v: &Value, ctx: &ToolContext) -> Result<Done, String> {
        let f = target(&ctx.db, v).await?;
        match self.engine()?.run(f.id, By::Bot(ctx.bot_id), "").await {
            Ok(_) => Ok(w::started(&f.name).into()),
            Err(Error::NoSteps) => Err(w::no_steps(&f.name)),
            Err(Error::AlreadyRunning) => Err(w::running(&f.name)),
            Err(e) => Err(err(e)),
        }
    }

    async fn stop_flow(&self, v: &Value, ctx: &ToolContext) -> Result<Done, String> {
        let f = target(&ctx.db, v).await?;
        let runs = ctx.db.unfinished_flow_runs().await.map_err(err)?;
        let mine: Vec<_> = runs.into_iter().filter(|r| r.flow_id == f.id).collect();
        let going = mine
            .iter()
            .find(|r| r.state != "queued")
            .or(mine.first())
            .ok_or_else(|| w::not_running(&f.name))?;
        self.engine()?.stop(going.id).await.map_err(err)?;
        Ok(w::stopped(&f.name).into())
    }

    async fn call(&self, v: Value, ctx: ToolContext) -> Result<Done, String> {
        let action = txt(&v, "action").to_lowercase();
        let db = ctx.db.clone();
        match action.as_str() {
            "list" => list(&db).await,
            "show" => show(&db, &v, &who(&db, ctx.bot_id).await?).await,
            "create" => create(&v, &ctx, &who(&db, ctx.bot_id).await?).await,
            "edit" => change(&v, &ctx, &who(&db, ctx.bot_id).await?).await,
            "run" => self.run_flow(&v, &ctx).await,
            "stop" => self.stop_flow(&v, &ctx).await,
            "delete" => {
                if v["id"].as_i64().is_none() {
                    return Err(w::DELETE_NEEDS_ID.to_owned());
                }
                let f = target(&db, &v).await?;
                db.delete_flow(f.id).await.map_err(err)?;
                Ok(w::deleted(&f.name).into())
            }
            other => Err(w::bad_action(other)),
        }
    }
}

impl Tool for WorkflowTool {
    fn name(&self) -> &str {
        "workflow"
    }

    fn description(&self) -> &str {
        w::DESC
    }

    fn schema(&self) -> Value {
        schema::schema()
    }

    fn kind(&self) -> Option<&'static str> {
        Some("write")
    }

    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            match self.call(args, ctx).await {
                Ok(Done {
                    text,
                    detail: Some(d),
                }) => ToolOutput::ok(text).with_detail(d),
                Ok(Done { text, detail: None }) => ToolOutput::ok(text),
                Err(why) => ToolOutput::error(why),
            }
        })
    }
}
