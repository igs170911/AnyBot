//! Starting an agent: `initialize`, then `session/new`.

use std::time::Duration;

use serde_json::{Value, json};
use tokio::time::timeout;

use super::wire::{Incoming, Peer, RpcError};
use super::{AgentSpec, Failure};

/// What the agent told about itself and its models.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Probe {
    /// `name version`, as the agent reports it.
    pub agent: String,
    /// Model ids the agent offers; empty if it did not say.
    pub models: Vec<String>,
    /// The model the session starts with.
    pub current_model: Option<String>,
    /// Id of the session config option that picks the model, when the agent
    /// offers models that way (`configOptions`) rather than as `models`.
    pub model_option: Option<String>,
}

/// A started agent with its session.
pub(super) struct Started {
    pub peer: Peer,
    pub session_id: String,
    pub probe: Probe,
}

/// Why a call during the start did not give a result.
enum CallError {
    Rpc(RpcError),
    Gone(String),
    Slow,
}

/// The agent says it needs a login: code -32000, or an auth word in the text.
pub(super) fn needs_login(e: &RpcError) -> bool {
    e.code == -32000 || e.message.to_ascii_lowercase().contains("auth")
}

/// Send a request and wait for its answer, refusing what the agent asks of
/// us meanwhile (this level of access allows nothing).
async fn call(
    peer: &mut Peer,
    method: &str,
    params: Value,
    wait: Duration,
) -> Result<Value, CallError> {
    let id = peer
        .request(method, params)
        .await
        .map_err(|_| CallError::Gone(peer.stderr_tail()))?;
    let work = async {
        loop {
            match peer.recv().await {
                Incoming::Response { id: got, result } if got == id => {
                    return result.map_err(CallError::Rpc);
                }
                Incoming::Request { id, method, .. } => {
                    let _ = super::turn::refuse(peer, id, &method).await;
                }
                Incoming::Closed => return Err(CallError::Gone(peer.stderr_tail())),
                _ => {}
            }
        }
    };
    timeout(wait, work).await.unwrap_or(Err(CallError::Slow))
}

fn failure(e: CallError) -> Failure {
    match e {
        CallError::Rpc(e) if needs_login(&e) => Failure::Login,
        CallError::Rpc(e) => Failure::Failed(format!("Agent 回了錯誤：{}", e.message)),
        CallError::Gone(tail) if tail.is_empty() => Failure::Failed("Agent 沒回應就結束了".into()),
        CallError::Gone(tail) => Failure::Failed(format!("Agent 沒回應就結束了：{tail}")),
        CallError::Slow => Failure::Failed("Agent 太久沒回應".into()),
    }
}

fn agent_label(init: &Value) -> String {
    let info = init.get("agentInfo");
    let text = |k: &str| info.and_then(|i| i.get(k)).and_then(Value::as_str);
    let name = text("title").or(text("name")).unwrap_or("Agent");
    match text("version") {
        Some(v) => format!("{name} {v}"),
        None => name.to_owned(),
    }
}

/// Values of a `select` config option, flattening grouped options.
fn option_values(opts: &[Value]) -> Vec<String> {
    let mut out = Vec::new();
    for o in opts {
        if let Some(v) = o.get("value").and_then(Value::as_str) {
            out.push(v.to_owned());
        } else if let Some(group) = o.get("options").and_then(Value::as_array) {
            out.extend(option_values(group));
        }
    }
    out
}

/// The models a new session offers: from the `configOptions` entry for the
/// model (category or id `model`) if there is one, else from the older
/// `models` field. Returns the ids, the current one and the option id.
fn read_models(new: &Value) -> (Vec<String>, Option<String>, Option<String>) {
    let config = new
        .get("configOptions")
        .and_then(Value::as_array)
        .and_then(|all| {
            all.iter().find(|o| {
                o.get("category").and_then(Value::as_str) == Some("model")
                    || o.get("id").and_then(Value::as_str) == Some("model")
            })
        });
    if let Some(o) = config {
        let ids = o
            .get("options")
            .and_then(Value::as_array)
            .map(|a| option_values(a))
            .unwrap_or_default();
        let current = o
            .get("currentValue")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let id = o.get("id").and_then(Value::as_str).map(str::to_owned);
        return (ids, current, id);
    }
    let Some(models) = new.get("models") else {
        return (Vec::new(), None, None);
    };
    let ids = models
        .get("availableModels")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|m| m.get("modelId").and_then(Value::as_str).map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let current = models
        .get("currentModelId")
        .and_then(Value::as_str)
        .map(str::to_owned);
    (ids, current, None)
}

/// Start the program and open a session in `cwd`. Level C: the agent may
/// not read or write files or run terminals through us.
pub(super) async fn start(
    spec: &AgentSpec,
    cwd: &std::path::Path,
    wait: Duration,
) -> Result<Started, Failure> {
    start_with(spec, cwd, wait, None).await
}

/// [`start`], sending `meta` as the `_meta` of `session/new`.
pub(super) async fn start_with(
    spec: &AgentSpec,
    cwd: &std::path::Path,
    wait: Duration,
    meta: Option<Value>,
) -> Result<Started, Failure> {
    let mut peer = Peer::spawn(&spec.command, cwd).await.map_err(|e| match e {
        super::wire::SpawnError::Missing => Failure::Missing,
        super::wire::SpawnError::Other(m) => Failure::Failed(m),
    })?;
    match open(&mut peer, cwd, wait, meta).await {
        Ok((session_id, probe)) => Ok(Started {
            peer,
            session_id,
            probe,
        }),
        Err(f) => {
            peer.kill().await;
            Err(f)
        }
    }
}

async fn open(
    peer: &mut Peer,
    cwd: &std::path::Path,
    wait: Duration,
    meta: Option<Value>,
) -> Result<(String, Probe), Failure> {
    let init = json!({
        "protocolVersion": 1,
        "clientCapabilities": {
            "fs": { "readTextFile": false, "writeTextFile": false },
            "terminal": false,
        },
        "clientInfo": { "name": "anybot", "title": "AnyBot", "version": "0.1.0" },
    });
    let info = call(peer, "initialize", init, wait)
        .await
        .map_err(failure)?;
    let mut new = json!({ "cwd": cwd.to_string_lossy(), "mcpServers": [] });
    if let Some(meta) = meta {
        new["_meta"] = meta;
    }
    let made = call(peer, "session/new", new, wait)
        .await
        .map_err(failure)?;
    let Some(session_id) = made.get("sessionId").and_then(Value::as_str) else {
        return Err(Failure::Failed("Agent 沒給會話代號".into()));
    };
    let (models, current_model, model_option) = read_models(&made);
    let probe = Probe {
        agent: agent_label(&info),
        models,
        current_model,
        model_option,
    };
    Ok((session_id.to_owned(), probe))
}

/// Ask the agent to switch model, through the config option `option` when
/// it has one, else `session/set_model`; false if it refused or did not answer.
pub(super) async fn set_model(
    peer: &mut Peer,
    session_id: &str,
    option: Option<&str>,
    model: &str,
    wait: Duration,
) -> bool {
    let (method, params) = match option {
        Some(id) => (
            "session/set_config_option",
            json!({ "sessionId": session_id, "configId": id, "value": model }),
        ),
        None => (
            "session/set_model",
            json!({ "sessionId": session_id, "modelId": model }),
        ),
    };
    call(peer, method, params, wait).await.is_ok()
}
