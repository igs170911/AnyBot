//! Filtering, per-Bot categorisation, summary extraction, and pagination for `GET /api/flows`.

use std::collections::{BTreeMap, HashMap};

use anybot_flows::{Graph, Judge, Kind, On};
use anybot_store::{Flow, FlowRun, Job};
use serde::Deserialize;
use serde_json::{Map, Value, json};

const DEFAULT_PAGE_SIZE: usize = 20;
const MAX_PAGE_SIZE: usize = 100;

/// Optional query parameters on `GET /api/flows`.
#[derive(Debug, Default, Deserialize)]
pub(super) struct ListQuery {
    /// Filter by Bot id (`"all"` or omitted = all, `"none"` = unassigned, numeric = Bot id).
    pub bot_id: Option<String>,
    /// Case-insensitive substring filter on workflow name.
    pub q: Option<String>,
    /// Trigger kind filter (`"all"`, `"manual"`, `"schedule"`, `"webhook"`, `"watch"`).
    pub trigger: Option<String>,
    /// 1-based page number; when both `page` and `page_size` are omitted, returns all matches.
    pub page: Option<usize>,
    /// Page size (clamped to `1..=100`).
    pub page_size: Option<usize>,
}

struct Summary {
    bot_ids: Vec<i64>,
    step_count: usize,
    trigger_kind: &'static str,
    schedule_paused: bool,
    last_run_state: Option<String>,
    last_run_ms: Option<i64>,
}

enum BotFilter {
    All,
    None,
    Bot(i64),
    Invalid,
}

fn parse_bot_filter(raw: Option<&str>) -> BotFilter {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return BotFilter::All;
    };
    if s.eq_ignore_ascii_case("all") {
        return BotFilter::All;
    }
    if s.eq_ignore_ascii_case("none") {
        return BotFilter::None;
    }
    s.parse::<i64>().map_or(BotFilter::Invalid, BotFilter::Bot)
}

fn trigger_str(on: On) -> &'static str {
    match on {
        On::Manual => "manual",
        On::Schedule => "schedule",
        On::Webhook => "webhook",
        On::Watch => "watch",
    }
}

fn push_unique(list: &mut Vec<i64>, id: i64) {
    if !list.contains(&id) {
        list.push(id);
    }
}

fn extract_summary(f: &Flow, job: Option<&Job>, last_run: Option<&FlowRun>) -> Summary {
    let mut bot_ids = Vec::new();
    let mut step_count = 0;
    let mut trigger_kind = "manual";
    if let Ok(g) = serde_json::from_str::<Graph>(&f.graph) {
        for n in &g.nodes {
            match &n.kind {
                Kind::Trigger { on, .. } => trigger_kind = trigger_str(*on),
                Kind::Bot { bot, .. }
                | Kind::Check {
                    judge: Judge::Bot { bot },
                    ..
                }
                | Kind::Output { bot: Some(bot), .. } => {
                    step_count += 1;
                    push_unique(&mut bot_ids, *bot);
                }
                Kind::Prompt { .. }
                | Kind::Material { .. }
                | Kind::Model { .. }
                | Kind::Check { .. }
                | Kind::Approve { .. }
                | Kind::Output { .. } => {
                    step_count += 1;
                }
            }
        }
    }
    Summary {
        bot_ids,
        step_count,
        trigger_kind,
        schedule_paused: job.is_some_and(|j| j.paused_ms.is_some()),
        last_run_state: last_run.map(|r| r.state.clone()),
        last_run_ms: last_run.map(|r| r.started_ms.unwrap_or(r.created_ms)),
    }
}

fn flow_view(f: &Flow, s: &Summary) -> Value {
    let graph: Value = serde_json::from_str(&f.graph).unwrap_or(Value::Null);
    json!({
        "id": f.id,
        "name": f.name,
        "graph": graph,
        "created_ms": f.created_ms,
        "updated_ms": f.updated_ms,
        "bot_ids": s.bot_ids,
        "step_count": s.step_count,
        "trigger_kind": s.trigger_kind,
        "schedule_paused": s.schedule_paused,
        "last_run_state": s.last_run_state,
        "last_run_ms": s.last_run_ms,
    })
}

fn matches_bot(filter: &BotFilter, summary: &Summary) -> bool {
    match *filter {
        BotFilter::All => true,
        BotFilter::None => summary.bot_ids.is_empty(),
        BotFilter::Bot(id) => summary.bot_ids.contains(&id),
        BotFilter::Invalid => false,
    }
}

fn paginate<'a>(
    items: &'a [(&'a Flow, Summary)],
    query: &ListQuery,
) -> (usize, usize, &'a [(&'a Flow, Summary)]) {
    let total = items.len();
    let paged = query.page.is_some() || query.page_size.is_some();
    let page = query.page.unwrap_or(1).max(1);
    if !paged {
        return (page, total.max(1), items);
    }
    let page_size = query
        .page_size
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .clamp(1, MAX_PAGE_SIZE);
    let start = page.saturating_sub(1).saturating_mul(page_size);
    let end = start.saturating_add(page_size).min(total);
    let slice = if start < total {
        &items[start..end]
    } else {
        &[]
    };
    (page, page_size, slice)
}

/// Build the `GET /api/flows` JSON response with filtering, per-Bot counts, and optional pagination.
pub(super) fn list_response(
    flows: &[Flow],
    jobs: &[Job],
    runs: &[FlowRun],
    query: &ListQuery,
) -> Value {
    let jobs_by_flow: HashMap<i64, &Job> = jobs.iter().map(|j| (j.ref_id, j)).collect();
    let runs_by_flow: HashMap<i64, &FlowRun> = runs.iter().map(|r| (r.flow_id, r)).collect();
    let needle = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);
    let want_trigger = query
        .trigger
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("all"));
    let bot_filter = parse_bot_filter(query.bot_id.as_deref());

    let mut base_matches: Vec<(&Flow, Summary)> = Vec::new();
    let mut bot_counts: BTreeMap<i64, usize> = BTreeMap::new();
    let mut unassigned_count: usize = 0;

    for f in flows {
        let summary = extract_summary(
            f,
            jobs_by_flow.get(&f.id).copied(),
            runs_by_flow.get(&f.id).copied(),
        );
        if let Some(ref q) = needle
            && !f.name.to_lowercase().contains(q)
        {
            continue;
        }
        if let Some(tr) = want_trigger
            && summary.trigger_kind != tr
        {
            continue;
        }
        if summary.bot_ids.is_empty() {
            unassigned_count += 1;
        } else {
            for &bid in &summary.bot_ids {
                *bot_counts.entry(bid).or_insert(0) += 1;
            }
        }
        base_matches.push((f, summary));
    }

    let filtered: Vec<(&Flow, Summary)> = base_matches
        .into_iter()
        .filter(|(_, s)| matches_bot(&bot_filter, s))
        .collect();
    let (page, page_size, slice) = paginate(&filtered, query);
    let views: Vec<Value> = slice.iter().map(|(f, s)| flow_view(f, s)).collect();
    let counts_obj: Map<String, Value> = bot_counts
        .into_iter()
        .map(|(id, n)| (id.to_string(), json!(n)))
        .collect();

    json!({
        "flows": views,
        "total": filtered.len(),
        "all_total": flows.len(),
        "page": page,
        "page_size": page_size,
        "bot_counts": Value::Object(counts_obj),
        "unassigned_count": unassigned_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_flow(id: i64, name: &str, graph: &Value) -> Flow {
        Flow {
            id,
            name: name.to_owned(),
            graph: graph.to_string(),
            created_ms: id,
            updated_ms: id,
        }
    }

    #[test]
    fn extract_summary_collects_unique_bots_across_node_types() {
        let g = json!({
            "nodes": [
                { "id": 1, "type": "trigger", "on": "webhook" },
                { "id": 2, "type": "bot", "bot": 7, "task": "a", "files": false },
                { "id": 3, "type": "check", "judge": { "by": "bot", "bot": 9 }, "condition": "ok" },
                { "id": 4, "type": "output", "bot": 7, "notify": false, "save": false, "text": "" }
            ],
            "edges": [],
            "notes": []
        });
        let s = extract_summary(&sample_flow(1, "Multi", &g), None, None);
        assert_eq!(s.bot_ids, vec![7, 9]);
        assert_eq!(s.step_count, 3);
        assert_eq!(s.trigger_kind, "webhook");
        assert!(!s.schedule_paused);
    }

    #[test]
    fn list_response_handles_invalid_bot_and_out_of_range_page() {
        let g = json!({
            "nodes": [{ "id": 1, "type": "trigger" }],
            "edges": [],
            "notes": []
        });
        let flows = vec![sample_flow(1, "One", &g)];
        let bad = list_response(
            &flows,
            &[],
            &[],
            &ListQuery {
                bot_id: Some("not-a-number".to_owned()),
                ..ListQuery::default()
            },
        );
        assert_eq!(bad["total"], 0);
        assert_eq!(bad["unassigned_count"], 1);

        let beyond = list_response(
            &flows,
            &[],
            &[],
            &ListQuery {
                page: Some(5),
                page_size: Some(2),
                ..ListQuery::default()
            },
        );
        assert_eq!(beyond["total"], 1);
        assert_eq!(beyond["flows"].as_array().unwrap().len(), 0);
    }
}
