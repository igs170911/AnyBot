//! `/api/now`: what the 「現在」 page shows — what waits for the person, what is being worked on,
//! what ended lately, and what is written down but not begun.

#[cfg(test)]
mod tests;

use anybot_agent::Item;
use anybot_flows::{Graph, Kind};
use anybot_store::{Device, FlowRun, NowThread, TodoThread};
use axum::extract::State;
use axum::routing::get;
use axum::{Extension, Json, Router};
use serde_json::{Value, json};

use super::projects::project_of;
use super::tasks::masker;
use crate::error::ApiError;
use crate::state::AppState;

/// Conversations that ended, at most.
const ENDED: usize = 8;
/// Messages read to find the card a conversation waits at: it is in the newest answer, and only
/// what the person said to it can come after.
const CARD_PAGE: u32 = 6;

pub fn routes() -> Router<AppState> {
    Router::new().route("/now", get(now))
}

fn view(t: &NowThread, mask: &impl Fn(&str) -> String) -> Value {
    let error = t.error.as_ref().map(
        |(kind, message, service)| json!({ "kind": kind, "message": mask(message), "provider_id": service }),
    );
    json!({
        "thread_id": t.thread_id, "bot_id": t.bot_id, "title": mask(&t.title),
        "text": mask(&t.text), "status": t.status, "started_ms": t.started_ms,
        "last_ms": t.last_ms, "ended_ms": t.ended_ms, "steps": t.steps, "stuck": t.stuck,
        "unseen": t.unseen, "line": mask(&t.line), "error": error,
        "project": t.project_dir.as_deref().map(project_of),
    })
}

/// The draft as it is: it is the person's own words, and what gets sent.
fn todo_view(t: &TodoThread) -> Value {
    json!({
        "thread_id": t.thread_id, "bot_id": t.bot_id, "title": t.title, "text": t.text,
        "begun": t.begun, "changed_ms": t.changed_ms, "project": t.project_dir.as_deref().map(project_of),
    })
}

/// The card the conversation waits at, with the answer it belongs to: the same one the chat shows.
async fn card(state: &AppState, thread: i64) -> Option<Value> {
    let page = state.agent().messages(thread, None, CARD_PAGE).await.ok()?;
    page.items.iter().rev().find_map(|i| match i {
        Item::Bot {
            turn_id,
            speaker,
            looped,
            ..
        } => looped
            .card
            .as_ref()
            .map(|c| json!({ "turn_id": turn_id, "speaker": speaker, "card": c })),
        _ => None,
    })
}

/// A workflow run that goes nowhere until the person says so: it waits at an approval card, or a
/// restart cut it off.
async fn flow(state: &AppState, r: &FlowRun) -> Result<Option<Value>, ApiError> {
    let Some(f) = state.db().get_flow(r.flow_id).await? else {
        return Ok(None);
    };
    let steps = state.db().flow_steps(r.id).await?;
    let at = steps.iter().find(|s| s.state == "waiting");
    let graph = match r.version_id {
        Some(v) => state.db().get_flow_version(v).await?.map(|v| v.graph),
        None => None,
    }
    .unwrap_or(f.graph);
    let asked = at.and_then(|s| {
        let g = serde_json::from_str::<Graph>(&graph).ok()?;
        let node = g.node(u64::try_from(s.node).ok()?)?;
        match &node.kind {
            Kind::Approve { prompt } => Some(prompt.clone()),
            _ => None,
        }
    });
    let since = at.and_then(|s| s.started_ms).unwrap_or(r.created_ms);
    Ok(Some(
        json!({ "run_id": r.id, "flow_id": r.flow_id, "name": f.name, "state": r.state,
                "prompt": asked.unwrap_or_default(), "since_ms": since }),
    ))
}

async fn now(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
) -> Result<Json<Value>, ApiError> {
    let mask = masker(&state).await;
    let (mut waiting, mut running, mut recent) = (Vec::new(), Vec::new(), Vec::new());
    for t in state.db().now_threads(&device.id, ENDED).await? {
        let mut v = view(&t, &mask);
        match t.status.as_str() {
            "waiting" => {
                v["ask"] = card(&state, t.thread_id).await.unwrap_or(Value::Null);
                waiting.push(v);
            }
            "running" => running.push(v),
            _ => recent.push(v),
        }
    }
    let mut flows = Vec::new();
    for r in state.db().unfinished_flow_runs().await? {
        if matches!(r.state.as_str(), "waiting" | "interrupted") {
            flows.extend(flow(&state, &r).await?);
        }
    }
    let todo: Vec<Value> = state
        .db()
        .todo_threads()
        .await?
        .iter()
        .map(todo_view)
        .collect();
    Ok(Json(json!({
        "todo": todo, "waiting": waiting, "flows": flows, "running": running, "recent": recent,
    })))
}
