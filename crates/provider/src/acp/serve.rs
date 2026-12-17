//! Handing the agent's requests to AnyBot's loop during a turn: permission
//! questions are answered with the loop's decision, and actions the agent
//! took by itself are counted (the loop may ask the user to stop it).

use std::future::Future;

use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::host::{Acting, HostLink, PermissionAsk};
use super::permission::{ask_of, is_own_mcp, outcome};
use super::turn::{Step, stopped};
use super::{AgentSpec, Live};
use crate::types::Event;

/// Wait for the loop's answer; `None` if the listener went away first (the
/// user pressed stop).
async fn wait(answer: impl Future<Output = bool>, tx: &mpsc::Sender<Event>) -> Option<bool> {
    tokio::select! {
        () = tx.closed() => None,
        v = answer => Some(v),
    }
}

/// `session/request_permission`: ask the loop, then pick the agent's option
/// that says what it decided.
pub(super) async fn permission(
    live: &mut Live,
    host: &HostLink,
    rid: Value,
    params: Value,
    prompt_id: u64,
    tx: &mpsc::Sender<Event>,
) -> Step {
    if is_own_mcp(&params, &mut live.calls) {
        // the real call is gated when it arrives through MCP
        let answer = json!({ "outcome": outcome(&params, true) });
        let _ = live.peer.reply(rid, answer).await;
        return Step::Go;
    }
    let ask = ask_of(&params, &mut live.calls);
    let Some(allow) = wait(host.permission(ask), tx).await else {
        return Step::Over(stopped(live, prompt_id).await);
    };
    let answer = json!({ "outcome": outcome(&params, allow) });
    let _ = live.peer.reply(rid, answer).await;
    Step::Go
}

/// The agent did something without asking: the loop counts it, and may say
/// to stop (the step limit was refused).
pub(super) async fn acted(
    live: &mut Live,
    spec: &AgentSpec,
    host: &HostLink,
    ask: PermissionAsk,
    prompt_id: u64,
    tx: &mpsc::Sender<Event>,
) -> Step {
    let what = ask.title.clone();
    let said = tokio::select! {
        () = tx.closed() => Acting::Stop,
        v = host.acted(ask) => v,
    };
    match said {
        Acting::Go => Step::Go,
        Acting::Stop => Step::Over(stopped(live, prompt_id).await),
        Acting::Guard => Step::Over(super::turn::guard(live, spec, prompt_id, &what, tx).await),
    }
}
