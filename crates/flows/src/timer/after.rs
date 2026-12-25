//! What a run's end means for its schedule: failures in a row pause it (FR-sch-10, 12), a Bot is asked to find out why
//! and repair it, and a run that is done again by hand lets a schedule that paused itself go on.

use std::time::{SystemTime, UNIX_EPOCH};

use anybot_core::limits::FLOW_REPAIR_EVERY_MS;
use anybot_core::{Lang, render_coded};
use anybot_store::{Db, FlowRun, NewEvent};
use serde_json::json;

use super::due::{bots_of, by_itself, coded};
use super::{KIND, go_on, schedule_event};
use crate::engine::Flows;
use crate::error::Error;
use crate::graph::{Graph, Kind};
use crate::hands::BotAsk;
use crate::words;

/// Failures a Bot cannot repair: someone stopped it, its Bot is gone, or the Bot's own model does not answer (that
/// was tried again already).
const NOT_REPAIRED: [&str; 4] = [
    "flow_stopped",
    "flow_bot_stopped",
    "flow_bot_gone",
    "flow_bot_failed",
];

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0))
}

/// A run's driver ended. Of the runs nobody asked for, one that failed adds to the failures in a row, pauses at two
/// and is given to a Bot to repair; one that was done clears them. Stopped and interrupted ones do not count.
pub(crate) async fn run_ended(flows: &Flows, run: i64) {
    let Ok(Some(r)) = flows.db().flow_run(run).await else {
        return;
    };
    let done = match r.state.as_str() {
        "done" => true,
        "failed" => false,
        _ => return,
    };
    let res = match (by_itself(&r), done) {
        (true, _) => count(flows.db(), &r, !done).await,
        (false, true) => works_again(flows, &r).await,
        (false, false) => return,
    };
    if let Err(e) = res {
        eprintln!("the end of a workflow run could not be counted: {e}");
    }
    if !done && let Err(e) = repair(flows, &r).await {
        eprintln!("a workflow could not be given to a Bot to repair: {e}");
    }
}

async fn count(db: &Db, r: &FlowRun, failed: bool) -> Result<(), Error> {
    let fails = db.job_ended(KIND, r.flow_id, failed).await?;
    if !failed || fails < 2 {
        return Ok(());
    }
    let name = db
        .get_flow(r.flow_id)
        .await?
        .map(|f| f.name)
        .unwrap_or_default();
    let why = coded(
        "flow_failed_twice",
        &json!({ "name": name, "n": fails, "why": r.why }),
    );
    let ev = schedule_event(r.flow_id, true, &why);
    db.pause_job(KIND, r.flow_id, &why, ev).await?;
    Ok(())
}

/// A run someone asked for was done: the workflow works, so the failures before it are over and a schedule that
/// paused itself goes on. One the person paused stays paused.
async fn works_again(flows: &Flows, r: &FlowRun) -> Result<(), Error> {
    let Some(job) = flows.db().job(KIND, r.flow_id).await? else {
        return Ok(());
    };
    if job.paused_ms.is_some() {
        if !job.paused_why.is_empty() {
            go_on(flows, &job, now_ms()).await?;
        }
    } else if job.fails > 0 {
        flows.db().job_ended(KIND, r.flow_id, false).await?;
    }
    Ok(())
}

/// Ask a Bot of the workflow to find out why run `r` failed and to repair it, once a day at most: it works under its
/// own permissions in a conversation of its own, and its trial run shows whether the workflow works again.
async fn repair(flows: &Flows, r: &FlowRun) -> Result<(), Error> {
    let db = flows.db();
    if anybot_core::decode(&r.why).is_some_and(|(code, _)| NOT_REPAIRED.contains(&code.as_str())) {
        return Ok(());
    }
    let (name, g) = flows.graph(r.flow_id).await?;
    let failed = db
        .flow_steps(r.id)
        .await?
        .into_iter()
        .find(|s| s.state == "failed")
        .and_then(|s| u64::try_from(s.node).ok());
    let Some(bot) = repairer(&g, failed) else {
        return Ok(());
    };
    let last = db.last_flow_repair(r.flow_id).await?;
    if last.is_some_and(|t| now_ms() - t < FLOW_REPAIR_EVERY_MS) {
        return Ok(());
    }
    let why = render_coded(Lang::ZhTw, &r.why);
    let ask = BotAsk {
        bot,
        text: words::repair(r.flow_id, &name, failed, &why),
        flow: name,
        step: 0,
        files: Vec::new(),
        key: format!("repair-{}", r.id),
        scheduled: false,
        repair: true,
    };
    let thread = flows
        .hands()
        .start_bot(ask)
        .await
        .map_err(|f| Error::Failed(f.0))?;
    let b = json!({ "flow_id": r.flow_id, "run_id": r.id, "thread_id": thread });
    db.append(NewEvent::new("flow.repair", "flow", b.to_string()))
        .await?;
    Ok(())
}

/// Who repairs the workflow: the Bot of the card that failed, else the first Bot it uses.
fn repairer(g: &Graph, failed: Option<u64>) -> Option<i64> {
    let own = failed.and_then(|n| g.node(n)).and_then(|n| match &n.kind {
        Kind::Bot { bot, .. } => Some(*bot),
        _ => None,
    });
    own.or_else(|| bots_of(g).first().copied())
}

#[cfg(test)]
#[path = "after_tests.rs"]
mod tests;
