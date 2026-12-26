//! The calendar of scheduled workflows (wiki 17 FR-sch-13 to 18): what ran
//! and what comes next in a stretch of days, and when a
//! rule being typed into the form would run next.

#[cfg(test)]
#[path = "schedule_tests.rs"]
mod tests;

use anybot_core::Zone;
use anybot_flows::{Clock, Graph, JOB_KIND, Kind, Rule, SystemClock};
use anybot_store::{CalendarRun, Flow, Job};
use axum::extract::{Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::flows::invalid;
use crate::error::ApiError;
use crate::state::AppState;

/// Longest stretch one request covers (a month view shows six weeks).
const MAX_SPAN_MS: i64 = 62 * 24 * 3_600_000;
/// Most upcoming times listed one by one per schedule in one stretch; a
/// schedule that comes round more often is listed as one line per day.
const PLANNED_KEPT: usize = 400;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/schedule", get(calendar))
        .route("/schedule/next", post(next))
}

#[derive(Deserialize)]
struct Span {
    from: i64,
    to: i64,
}

/// The Bot cards in the order a run takes, each with what it is asked to do.
/// The first one's avatar and task are what the calendar shows.
fn bot_cards(g: &Graph) -> Vec<(i64, String)> {
    g.order()
        .into_iter()
        .filter_map(|id| g.node(id))
        .filter_map(|n| match &n.kind {
            Kind::Bot { bot, task, .. } => Some((*bot, task.clone())),
            _ => None,
        })
        .collect()
}

/// When a workflow is listed: the stretch, now, and the time zone in use (FR-set-14).
struct Seen<'a> {
    span: &'a Span,
    now: i64,
    zone: Zone,
}

/// One scheduled workflow and the times it comes round in the stretch.
fn item(f: &Flow, g: &Graph, rule: &Rule, job: Option<&Job>, seen: &Seen) -> Value {
    let Seen { span, now, zone } = *seen;
    let cards = bot_cards(g);
    let mut bots: Vec<i64> = Vec::new();
    for (b, _) in &cards {
        if !bots.contains(b) {
            bots.push(*b);
        }
    }
    let task = cards.into_iter().next().map(|(_, t)| t).unwrap_or_default();
    let anchor = job.map_or(now, |j| j.anchor_ms);
    let next = job.map_or_else(|| rule.next(zone, anchor, now), |j| j.next_ms);
    let start = span.from.max(now);
    let (planned, days) = planned(rule, zone, anchor, (start, span.to));
    json!({ "id": f.id, "name": f.name, "bot": bots.first(), "bots": bots,
            "task": task, "rule": rule,
            "next_ms": next,
            "paused": job.is_some_and(|j| j.paused_ms.is_some()),
            "paused_why": job.map(|j| j.paused_why.clone()).unwrap_or_default(),
            "last_ms": job.and_then(|j| j.last_ms),
            "planned": planned, "planned_days": days })
}

/// The times a rule comes round in `(from, to)`: listed one by one, or, when
/// there are too many (every 5 minutes), one `{at_ms, count}` per day (the
/// first time of the day and how many) so the whole stretch is covered
/// (FR-sch-13, 20).
fn planned(rule: &Rule, zone: Zone, anchor: i64, (from, to): (i64, i64)) -> (Vec<i64>, Vec<Value>) {
    if from >= to {
        return (Vec::new(), Vec::new());
    }
    let few = rule.times(zone, anchor, from - 1, to, PLANNED_KEPT);
    if few.count <= few.kept.len() {
        return (few.kept, Vec::new());
    }
    let all = rule.times(zone, anchor, from - 1, to, few.count).kept;
    let mut days: Vec<(i64, i64, usize)> = Vec::new();
    for t in all {
        let d = zone.day(t);
        match days.last_mut() {
            Some(last) if last.0 == d => last.2 += 1,
            _ => days.push((d, t, 1)),
        }
    }
    let days = days
        .into_iter()
        .map(|(_, at, count)| json!({ "at_ms": at, "count": count }))
        .collect();
    (Vec::new(), days)
}

fn run_view(c: &CalendarRun) -> Value {
    let r = &c.run;
    json!({ "id": r.id, "flow_id": r.flow_id, "by": r.by, "state": r.state, "why": r.why,
            "unchanged": r.unchanged, "at_ms": r.started_ms.unwrap_or(r.created_ms),
            "ended_ms": r.ended_ms, "thread_id": c.thread_id, "unverified": c.unverified })
}

async fn calendar(
    State(state): State<AppState>,
    Query(span): Query<Span>,
) -> Result<Json<Value>, ApiError> {
    if span.to < span.from || span.to - span.from > MAX_SPAN_MS {
        return Err(ApiError::bad("schedule_bad_span"));
    }
    let now = SystemClock.now_ms();
    let seen = Seen {
        span: &span,
        now,
        zone: anybot_tools::zone(state.db()).await,
    };
    let jobs = state.db().jobs(JOB_KIND).await?;
    let mut items = Vec::new();
    let mut ids = Vec::new();
    for f in state.db().list_flows().await? {
        let Ok(g) = serde_json::from_str::<Graph>(&f.graph) else {
            continue;
        };
        let Some(rule) = g.schedule() else {
            continue;
        };
        let job = jobs.iter().find(|j| j.ref_id == f.id);
        items.push(item(&f, &g, rule, job, &seen));
        ids.push(f.id);
    }
    let runs = state.db().calendar_runs(&ids, span.from, span.to).await?;
    let runs: Vec<Value> = runs.iter().map(run_view).collect();
    Ok(Json(
        json!({ "now_ms": now, "schedules": items, "runs": runs }),
    ))
}

#[derive(Deserialize)]
struct NextBody {
    rule: Value,
}

/// When a rule would run next, for the form's 「下次：…」 (FR-sch-18); a
/// wrong rule answers with the same code saving it would.
async fn next(
    State(state): State<AppState>,
    Json(b): Json<NextBody>,
) -> Result<Json<Value>, ApiError> {
    let rule: Rule = serde_json::from_value(b.rule).map_err(|_| ApiError::bad("flow_bad_graph"))?;
    if let Some(p) = rule.problem() {
        return Err(invalid(&p));
    }
    let now = SystemClock.now_ms();
    match rule.next(anybot_tools::zone(state.db()).await, now, now) {
        Some(t) => Ok(Json(json!({ "next_ms": t }))),
        None => Err(ApiError::bad(anybot_flows::Invalid::RuleNever.code())),
    }
}
