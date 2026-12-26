//! One prompt turn: stream the agent's updates, refuse what level C forbids.

use anybot_core::coded;
use std::io;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::{Instant, timeout_at};

use super::client;
use super::handshake::needs_login;
use super::host::HostLink;
use super::internal;
use super::permission;
use super::serve;
use super::wire::{Incoming, Peer};
use super::{AgentSpec, Live};
use crate::error::{ErrorKind, ProviderError};
use crate::types::{DoneReason, Event};

/// How long the agent has to answer `session/cancel` before it is killed.
pub(super) const CANCEL_GRACE: Duration = Duration::from_secs(2);

/// What one `session/update` means for the chat.
#[derive(Debug, PartialEq)]
pub(super) enum Update {
    Text(String),
    Thought(String),
    /// A tool call that is already running or done: the agent did not ask.
    Acted,
    /// The subscription's allowance, as the agent reports it.
    Plan(Event),
    Ignore,
}

/// Read `used` and `size` of a `usage_update`; an agent that does not know yet says 0.
fn context_usage(update: &Value) -> Option<Event> {
    if update.get("sessionUpdate").and_then(Value::as_str) != Some("usage_update") {
        return None;
    }
    let num = |k: &str| update.get(k).and_then(Value::as_u64).filter(|n| *n > 0);
    Some(Event::ContextUsage {
        used: num("used")?,
        size: num("size")?,
    })
}

/// Read `_meta["_claude/rateLimit"]` of a `usage_update`.
fn plan_usage(update: &Value) -> Option<Event> {
    let info = update.pointer("/_meta/_claude~1rateLimit")?;
    let kind = info
        .get("rateLimitType")
        .and_then(Value::as_str)?
        .to_owned();
    // At most 1 is a fraction; above 1 the agent already said percent.
    let percent = info
        .get("utilization")
        .and_then(Value::as_f64)
        .map(|u| if u <= 1.0 { u * 100.0 } else { u })
        .map(|p| (p * 100.0).round() / 100.0);
    let resets_at_ms = info
        .get("resetsAt")
        .and_then(Value::as_f64)
        .map(|s| (s * 1000.0) as i64);
    let status = info
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("allowed")
        .to_owned();
    Some(Event::PlanUsage {
        kind,
        percent,
        resets_at_ms,
        status,
    })
}

/// Read one `update` object of a `session/update` notification.
pub(super) fn classify(update: &Value) -> Update {
    let text = || {
        update
            .pointer("/content/text")
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
    };
    match update.get("sessionUpdate").and_then(Value::as_str) {
        Some("agent_message_chunk") => text().map_or(Update::Ignore, Update::Text),
        Some("agent_thought_chunk") => text().map_or(Update::Ignore, Update::Thought),
        Some("tool_call") => {
            let kind = update
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("other");
            let status = update.get("status").and_then(Value::as_str);
            let acting = matches!(status, Some("in_progress" | "completed"));
            if kind != "think" && acting {
                Update::Acted
            } else {
                Update::Ignore
            }
        }
        Some("usage_update") => plan_usage(update).map_or(Update::Ignore, Update::Plan),
        _ => Update::Ignore,
    }
}

/// Answer a request of the agent where nothing is listening: permission is
/// cancelled, everything else (files, terminals, unknown) is an error.
pub(super) async fn refuse(peer: &mut Peer, id: Value, method: &str) -> io::Result<()> {
    if method == "session/request_permission" {
        peer.reply(id, json!({ "outcome": { "outcome": "cancelled" } }))
            .await
    } else {
        peer.reply_error(id, -32601, crate::words::CHAT_ONLY).await
    }
}

/// How a turn ended, for the pool.
pub(super) struct Ended {
    /// The program may be used for the next turn.
    pub keep: bool,
    /// The user stopped the turn, so its program was ended on purpose.
    pub stopped: bool,
}

impl Ended {
    fn over(keep: bool) -> Self {
        Self {
            keep,
            stopped: false,
        }
    }
}

async fn emit(tx: &mpsc::Sender<Event>, e: Event) -> bool {
    tx.send(e).await.is_ok()
}

fn stop_reason(r: &Value) -> DoneReason {
    match r.get("stopReason").and_then(Value::as_str) {
        Some("end_turn") => DoneReason::Stop,
        Some("max_tokens") => DoneReason::Length,
        _ => DoneReason::Other,
    }
}

/// Tell the agent to stop, give it a short while to say so, then end the
/// program either way (a stop ends the CLI).
pub(super) async fn cancel(live: &mut Live, prompt_id: u64) {
    let params = json!({ "sessionId": live.session_id });
    if live.peer.notify("session/cancel", params).await.is_ok() {
        let until = Instant::now() + CANCEL_GRACE;
        loop {
            match timeout_at(until, live.peer.recv()).await {
                Ok(Incoming::Response { id, .. }) if id == prompt_id => break,
                Ok(Incoming::Request { id, method, .. }) => {
                    let _ = refuse(&mut live.peer, id, &method).await;
                }
                Ok(Incoming::Closed) | Err(_) => break,
                Ok(_) => {}
            }
        }
    }
    live.peer.kill().await;
}

/// Send `prompt` (its content blocks) as the next prompt and stream what comes back as events.
/// `idle` is the longest silence allowed. Stops when `tx` is closed.
pub(super) async fn run(
    live: &mut Live,
    spec: &AgentSpec,
    prompt: &[Value],
    tx: &mpsc::Sender<Event>,
    idle: Duration,
    host: Option<&HostLink>,
) -> Ended {
    let params = json!({
        "sessionId": live.session_id,
        "prompt": prompt,
    });
    let Ok(id) = live.peer.request("session/prompt", params).await else {
        let tail = live.peer.stderr_tail();
        emit(tx, Event::error(gone(&tail))).await;
        return Ended::over(false);
    };
    loop {
        let msg = tokio::select! {
            () = tx.closed() => return stopped(live, id).await,
            m = tokio::time::timeout(idle, live.peer.recv()) => m,
        };
        let Ok(msg) = msg else {
            live.peer.kill().await;
            let e = ProviderError {
                kind: ErrorKind::Temporary,
                message: coded("agent_stalled", &[("name", &spec.name)]),
            };
            emit(tx, Event::error(e)).await;
            return Ended::over(false);
        };
        match step(live, spec, (msg, host), id, tx).await {
            Step::Go => {}
            Step::Over(ended) => return ended,
        }
    }
}

pub(super) enum Step {
    Go,
    Over(Ended),
}

/// The listener went away: cancel, end the program, say it was a stop.
pub(super) async fn stopped(live: &mut Live, prompt_id: u64) -> Ended {
    cancel(live, prompt_id).await;
    Ended {
        keep: false,
        stopped: true,
    }
}

fn gone(tail: &str) -> ProviderError {
    let message = if tail.is_empty() {
        coded("agent_exited", &[])
    } else {
        coded("agent_exited_tail", &[("tail", tail)])
    };
    ProviderError {
        kind: ErrorKind::Other,
        message,
    }
}

async fn step(
    live: &mut Live,
    spec: &AgentSpec,
    (msg, host): (Incoming, Option<&HostLink>),
    id: u64,
    tx: &mpsc::Sender<Event>,
) -> Step {
    match msg {
        Incoming::Notification { method, params } if method == "session/update" => {
            let update = params.get("update").unwrap_or(&Value::Null);
            if let Some(host) = host
                && let Some(next) = host_update(live, spec, host, update, id, tx).await
            {
                return next;
            }
            // the same update may also tell the plan's allowance
            if let Some(ev) = context_usage(update)
                && !emit(tx, ev).await
            {
                return Step::Over(stopped(live, id).await);
            }
            let ev = match classify(update) {
                Update::Text(text) => Event::TextDelta { text },
                Update::Thought(text) => Event::ThinkingDelta { text },
                Update::Plan(e) => e,
                Update::Acted => return acted(live, spec, id, update, tx).await,
                Update::Ignore => return Step::Go,
            };
            if emit(tx, ev).await {
                Step::Go
            } else {
                Step::Over(stopped(live, id).await)
            }
        }
        Incoming::Request {
            id: rid,
            method,
            params,
        } => {
            if let (Some(host), "session/request_permission") = (host, method.as_str()) {
                return serve::permission(live, host, rid, params, id, tx).await;
            }
            if client::is_client(&method) {
                return client::serve(live, host, (rid, &method, params), id, tx).await;
            }
            let _ = refuse(&mut live.peer, rid, &method).await;
            Step::Go
        }
        Incoming::Response { id: got, result } if got == id => {
            let ev = match result {
                Ok(r) => Event::Done {
                    reason: stop_reason(&r),
                },
                Err(e) if needs_login(&e) => Event::error(login_error(spec)),
                Err(e) => Event::error(ProviderError {
                    kind: ErrorKind::Other,
                    message: coded("agent_error", &[("why", &e.message)]),
                }),
            };
            emit(tx, ev).await;
            Step::Over(Ended::over(true))
        }
        Incoming::Closed => {
            emit(tx, Event::error(gone(&live.peer.stderr_tail()))).await;
            Step::Over(Ended::over(false))
        }
        _ => Step::Go,
    }
}

/// What the loop must see of an update before it goes on as text or a plan:
/// the agent's own actions and how the calls it was allowed came out. `None`
/// when the update is not for the loop.
async fn host_update(
    live: &mut Live,
    spec: &AgentSpec,
    host: &HostLink,
    update: &Value,
    id: u64,
    tx: &mpsc::Sender<Event>,
) -> Option<Step> {
    // the loop sees what the agent does; nothing is cut off here
    if let Some(mut ask) = permission::acted(update, &mut live.calls) {
        let inside = permission::inside(&ask, &live.cwd);
        ask.own = internal::own_place(live.in_work, live.confined, inside)
            || permission::is_internal(&ask.id, &live.calls, &spec.kind);
        let next = serve::acted(live, spec, host, ask, id, tx).await;
        if matches!(next, Step::Go) {
            settle(host, &live.calls, update).await;
        }
        return Some(next);
    }
    settle(host, &live.calls, update).await;
    (classify(update) == Update::Acted).then_some(Step::Go)
}

/// Tell the loop how a call the agent made came out, when the update says so.
async fn settle(host: &HostLink, calls: &permission::Calls, update: &Value) {
    if let Some((id, ok)) = permission::settled(update) {
        let edit = if ok {
            permission::edit_of(&id, calls)
        } else {
            None
        };
        host.settled(id, ok, edit).await;
    }
}

/// The agent started working without asking: stop it and say so.
async fn acted(
    live: &mut Live,
    spec: &AgentSpec,
    id: u64,
    update: &Value,
    tx: &mpsc::Sender<Event>,
) -> Step {
    let what = update
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or_default();
    Step::Over(guard(live, spec, id, what, tx).await)
}

/// Most characters of what the agent did that the notice shows.
const WHAT_CHARS: usize = 80;

/// Stop an agent that acted before asking, and say so: what it did (`what`,
/// the agent's title for it, may be empty) and what the person can do.
pub(super) async fn guard(
    live: &mut Live,
    spec: &AgentSpec,
    id: u64,
    what: &str,
    tx: &mpsc::Sender<Event>,
) -> Ended {
    cancel(live, id).await;
    let what: String = what.chars().take(WHAT_CHARS).collect();
    let text = if what.trim().is_empty() {
        coded("agent_acted_unasked", &[("name", &spec.name)])
    } else {
        coded(
            "agent_acted_unasked_what",
            &[("name", &spec.name), ("what", what.trim())],
        )
    };
    emit(tx, Event::Notice { text }).await;
    emit(
        tx,
        Event::Done {
            reason: DoneReason::Other,
        },
    )
    .await;
    Ended::over(false)
}

/// The error for an agent that is not signed in.
pub(super) fn login_error(spec: &AgentSpec) -> ProviderError {
    ProviderError {
        kind: ErrorKind::AuthInvalid,
        message: coded(
            "agent_login",
            &[("name", &spec.name), ("login", &spec.login)],
        ),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Update, classify, context_usage};
    use crate::types::Event;

    #[test]
    fn updates_are_read_by_kind() {
        let chunk =
            |k: &str| json!({"sessionUpdate": k, "content": {"type": "text", "text": "hi"}});
        assert_eq!(
            classify(&chunk("agent_message_chunk")),
            Update::Text("hi".into())
        );
        assert_eq!(
            classify(&chunk("agent_thought_chunk")),
            Update::Thought("hi".into())
        );
        assert_eq!(classify(&chunk("plan")), Update::Ignore);
        assert_eq!(
            classify(&json!({"sessionUpdate": "available_commands_update"})),
            Update::Ignore
        );
        let tool = |kind: &str, status: &str| json!({"sessionUpdate": "tool_call", "toolCallId": "1", "kind": kind, "status": status});
        assert_eq!(classify(&tool("execute", "in_progress")), Update::Acted);
        assert_eq!(classify(&tool("read", "completed")), Update::Acted);
        assert_eq!(classify(&tool("execute", "pending")), Update::Ignore);
        assert_eq!(classify(&tool("think", "in_progress")), Update::Ignore);
    }

    #[test]
    fn rate_limit_becomes_percent_and_milliseconds() {
        let usage = |u: f64| {
            json!({"sessionUpdate": "usage_update", "_meta": {"_claude/rateLimit": {
                "status": "allowed_warning", "rateLimitType": "five_hour",
                "utilization": u, "resetsAt": 1_800_000_000}}})
        };
        let want = |p: f64| {
            Update::Plan(Event::PlanUsage {
                kind: "five_hour".into(),
                percent: Some(p),
                resets_at_ms: Some(1_800_000_000_000),
                status: "allowed_warning".into(),
            })
        };
        assert_eq!(classify(&usage(0.32)), want(32.0));
        assert_eq!(classify(&usage(18.0)), want(18.0));
        let plain = json!({"sessionUpdate": "usage_update", "used": 5});
        assert_eq!(classify(&plain), Update::Ignore);
    }

    #[test]
    fn the_agents_own_length_is_read_when_it_knows_it() {
        let said = |used: u64, size: u64| {
            context_usage(&json!({"sessionUpdate": "usage_update", "used": used, "size": size}))
        };
        let (used, size) = (62_000, 1_000_000);
        assert_eq!(said(used, size), Some(Event::ContextUsage { used, size }));
        assert_eq!(said(0, size), None);
        assert_eq!(said(used, 0), None);
        let other = json!({"sessionUpdate": "plan", "used": 5, "size": 9});
        assert_eq!(context_usage(&other), None);
    }
}
