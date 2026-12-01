//! One prompt turn: stream the agent's updates, refuse what level C forbids.

use std::io;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::{Instant, timeout_at};

use super::handshake::needs_login;
use super::wire::{Incoming, Peer};
use super::{AgentSpec, Live};
use crate::error::{ErrorKind, ProviderError};
use crate::types::{DoneReason, Event};

/// How long the agent has to answer `session/cancel` before it is killed.
pub(super) const CANCEL_GRACE: Duration = Duration::from_secs(2);

/// What one `session/update` means for the chat.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Update {
    Text(String),
    Thought(String),
    /// A tool call that is already running or done: the agent did not ask.
    Acted,
    Ignore,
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
        _ => Update::Ignore,
    }
}

/// Answer a request of the agent: permission is cancelled, everything else
/// (files, terminals, unknown) is an error.
pub(super) async fn refuse(peer: &mut Peer, id: Value, method: &str) -> io::Result<()> {
    if method == "session/request_permission" {
        peer.reply(id, json!({ "outcome": { "outcome": "cancelled" } }))
            .await
    } else {
        peer.reply_error(id, -32601, "這個 Agent 只能聊天，不能用這項功能")
            .await
    }
}

/// How a turn ended, for the pool.
pub(super) struct Ended {
    /// The program may be used for the next turn.
    pub keep: bool,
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

/// Tell the agent to stop and wait a short while for it to say so. Returns
/// whether it answered (the program is still good).
pub(super) async fn cancel(live: &mut Live, prompt_id: u64) -> bool {
    let params = json!({ "sessionId": live.session_id });
    if live.peer.notify("session/cancel", params).await.is_err() {
        live.peer.kill().await;
        return false;
    }
    let until = Instant::now() + CANCEL_GRACE;
    loop {
        match timeout_at(until, live.peer.recv()).await {
            Ok(Incoming::Response { id, .. }) if id == prompt_id => return true,
            Ok(Incoming::Request { id, method, .. }) => {
                let _ = refuse(&mut live.peer, id, &method).await;
            }
            Ok(Incoming::Closed) => return false,
            Ok(_) => {}
            Err(_) => {
                live.peer.kill().await;
                return false;
            }
        }
    }
}

/// Send `text` as the next prompt and stream what comes back as events.
/// `idle` is the longest silence allowed. Stops when `tx` is closed.
pub(super) async fn run(
    live: &mut Live,
    spec: &AgentSpec,
    text: &str,
    tx: &mpsc::Sender<Event>,
    idle: Duration,
) -> Ended {
    let params = json!({
        "sessionId": live.session_id,
        "prompt": [{ "type": "text", "text": text }],
    });
    let Ok(id) = live.peer.request("session/prompt", params).await else {
        let tail = live.peer.stderr_tail();
        emit(tx, Event::error(gone(&tail))).await;
        return Ended { keep: false };
    };
    loop {
        let msg = tokio::select! {
            () = tx.closed() => return Ended { keep: cancel(live, id).await },
            m = tokio::time::timeout(idle, live.peer.recv()) => m,
        };
        let Ok(msg) = msg else {
            live.peer.kill().await;
            let e = ProviderError {
                kind: ErrorKind::Temporary,
                message: format!("{} 太久沒有輸出，已經停掉", spec.name),
            };
            emit(tx, Event::error(e)).await;
            return Ended { keep: false };
        };
        match step(live, spec, msg, id, tx).await {
            Step::Go => {}
            Step::Over(keep) => return Ended { keep },
        }
    }
}

enum Step {
    Go,
    Over(bool),
}

fn gone(tail: &str) -> ProviderError {
    let message = if tail.is_empty() {
        "Agent 程序突然結束了".to_owned()
    } else {
        format!("Agent 程序突然結束了：{tail}")
    };
    ProviderError {
        kind: ErrorKind::Other,
        message,
    }
}

async fn step(
    live: &mut Live,
    spec: &AgentSpec,
    msg: Incoming,
    id: u64,
    tx: &mpsc::Sender<Event>,
) -> Step {
    match msg {
        Incoming::Notification { method, params } if method == "session/update" => {
            let update = params.get("update").unwrap_or(&Value::Null);
            let ev = match classify(update) {
                Update::Text(text) => Event::TextDelta { text },
                Update::Thought(text) => Event::ThinkingDelta { text },
                Update::Acted => return acted(live, spec, id, tx).await,
                Update::Ignore => return Step::Go,
            };
            if emit(tx, ev).await {
                Step::Go
            } else {
                Step::Over(cancel(live, id).await)
            }
        }
        Incoming::Request { id, method, .. } => {
            let _ = refuse(&mut live.peer, id, &method).await;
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
                    message: format!("Agent 回了錯誤：{}", e.message),
                }),
            };
            emit(tx, ev).await;
            Step::Over(true)
        }
        Incoming::Closed => {
            emit(tx, Event::error(gone(&live.peer.stderr_tail()))).await;
            Step::Over(false)
        }
        _ => Step::Go,
    }
}

/// The agent started working without asking: stop it and say so.
async fn acted(live: &mut Live, spec: &AgentSpec, id: u64, tx: &mpsc::Sender<Event>) -> Step {
    cancel(live, id).await;
    live.peer.kill().await;
    let text = format!("{} 沒先問就動手，已經停下來", spec.name);
    emit(tx, Event::Notice { text }).await;
    emit(
        tx,
        Event::Done {
            reason: DoneReason::Other,
        },
    )
    .await;
    Step::Over(false)
}

/// The error for an agent that is not signed in.
pub(super) fn login_error(spec: &AgentSpec) -> ProviderError {
    ProviderError {
        kind: ErrorKind::AuthInvalid,
        message: format!("{} 還沒登入，請在主機上執行 {}", spec.name, spec.login),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Update, classify};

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
}
