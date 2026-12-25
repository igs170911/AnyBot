//! A workflow's notifications (wiki 18 FR-wf-8, 9, 15, 16; wiki 17 FR-sch-10,
//! 11, 17, 18): waiting for the person, an output card's 「通知你」, a failed
//! run with the step and the reason, a run refused for a full line, a schedule
//! paused by itself, and a scheduled run's answer unless it did not change.

use anybot_flows::{Graph, Kind};
use anybot_store::{Event, FlowRun, PushKind};
use serde_json::{Value, json};

use super::notify::{Notice, first_line, notify};
use crate::state::AppState;

/// Text the device writes in its own language: `@i18n:{"code":…,"params":…}`.
pub(super) fn coded(code: &str, params: &Value) -> String {
    format!("@i18n:{}", json!({ "code": code, "params": params }))
}

/// Tell the devices about a `flow.*` event, if it is one people are told about.
pub(super) async fn handle(state: &AppState, e: &Event) {
    if let Some(n) = notice_for(state, e).await {
        notify(state, &n).await;
    }
}

/// What a `flow.*` event tells people, if anything.
async fn notice_for(state: &AppState, e: &Event) -> Option<Notice> {
    let b: Value = serde_json::from_str(&e.data.body).unwrap_or(Value::Null);
    match e.data.kind.as_str() {
        "flow.step" if b["state"] == "waiting" => waiting(state, &b).await,
        "flow.run" => run(state, &b).await,
        "flow.schedule" if b["paused"] == true => paused(state, &b).await,
        "flow.notice" => {
            let flow = b["flow_id"].as_i64().unwrap_or(0);
            let text = b["text"].as_str().unwrap_or("").chars().take(200).collect();
            Some(of_flow(state, flow, PushKind::Done, text).await)
        }
        _ => None,
    }
}

/// A notice about workflow `flow`: titled with its name, opening its page.
async fn of_flow(state: &AppState, flow: i64, kind: PushKind, body: String) -> Notice {
    let title = match state.db().get_flow(flow).await {
        Ok(Some(f)) => f.name,
        _ => "AnyBot".to_owned(),
    };
    Notice {
        kind,
        thread_id: None,
        tag: format!("flow-{flow}"),
        url: format!("#/automation/{flow}"),
        title,
        body,
    }
}

/// The run and the picture it runs on (the version kept for it, else the workflow's own).
async fn run_and_graph(state: &AppState, run: i64) -> Option<(FlowRun, Graph)> {
    let r = state.db().flow_run(run).await.ok()??;
    let kept = match r.version_id {
        Some(v) => state
            .db()
            .get_flow_version(v)
            .await
            .ok()
            .flatten()
            .map(|v| v.graph),
        None => None,
    };
    let text = match kept {
        Some(g) => g,
        None => state.db().get_flow(r.flow_id).await.ok()??.graph,
    };
    let g = serde_json::from_str(&text).unwrap_or_default();
    Some((r, g))
}

/// A card waits for the person: 「等你確認：…」 (FR-wf-8).
async fn waiting(state: &AppState, b: &Value) -> Option<Notice> {
    let (r, g) = run_and_graph(state, b["run_id"].as_i64()?).await?;
    let node = g.node(b["node"].as_u64()?)?;
    let prompt = match &node.kind {
        Kind::Approve { prompt } => first_line(prompt),
        _ => String::new(),
    };
    let body = coded("push_flow_waiting", &json!({ "prompt": prompt }));
    Some(of_flow(state, r.flow_id, PushKind::Approve, body).await)
}

/// A run failed (with the step and why, FR-wf-16, FR-sch-18), was refused
/// for a full line (FR-wf-15), or a scheduled one was done with a new
/// answer (FR-sch-17).
async fn run(state: &AppState, b: &Value) -> Option<Notice> {
    match b["state"].as_str()? {
        "refused" => {
            let flow = b["flow_id"].as_i64()?;
            let body = coded("push_flow_refused", &json!({}));
            Some(of_flow(state, flow, PushKind::Done, body).await)
        }
        "failed" => failed(state, b["run_id"].as_i64()?).await,
        "done" if b["unchanged"] != true => answered(state, b["run_id"].as_i64()?).await,
        _ => None,
    }
}

async fn failed(state: &AppState, run: i64) -> Option<Notice> {
    let (r, g) = run_and_graph(state, run).await?;
    let steps = state.db().flow_steps(run).await.ok()?;
    let at = steps.iter().find(|s| s.state == "failed");
    let k = at
        .and_then(|s| {
            g.order()
                .iter()
                .position(|n| i64::try_from(*n).ok() == Some(s.node))
        })
        .unwrap_or(0);
    let body = coded(
        "push_flow_failed",
        &json!({ "k": k.to_string(), "why": r.why }),
    );
    Some(of_flow(state, r.flow_id, PushKind::Done, body).await)
}

/// A scheduled run, or one a changed page started, is done: the answer's first line, opening its conversation.
async fn answered(state: &AppState, run: i64) -> Option<Notice> {
    let (r, g) = run_and_graph(state, run).await?;
    if !matches!(r.by.as_str(), "schedule" | "watch") {
        return None;
    }
    let mut steps = state.db().flow_steps(run).await.ok()?;
    steps.retain(|s| s.state == "done" && s.thread_id.is_some());
    let last = steps.into_iter().max_by_key(|s| s.ended_ms)?;
    let mut n = of_flow(state, r.flow_id, PushKind::Done, first_line(&last.output)).await;
    let bot = g
        .node(u64::try_from(last.node).ok()?)
        .and_then(|n| match &n.kind {
            Kind::Bot { bot, .. } => Some(*bot),
            _ => None,
        });
    if let (Some(bot), Some(thread)) = (bot, last.thread_id) {
        n.url = format!("#/chat/{bot}/{thread}");
    }
    Some(n)
}

/// A schedule paused by itself: failed twice in a row, or its Bot is gone
/// (FR-sch-10); the reason says which. One the person paused says nothing.
async fn paused(state: &AppState, b: &Value) -> Option<Notice> {
    let why = b["why"].as_str().filter(|w| !w.is_empty())?;
    let flow = b["flow_id"].as_i64()?;
    Some(of_flow(state, flow, PushKind::Done, why.to_owned()).await)
}

#[cfg(test)]
#[path = "flow_tests.rs"]
mod tests;
