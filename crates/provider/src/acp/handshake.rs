//! Starting an agent: `initialize`, then `session/new`.

use anybot_core::coded;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::time::timeout;

use super::level::Level;
use super::offer::read_models;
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
    /// What the agent can do with AnyBot's help.
    pub level: Level,
}

/// How the agent can take a session back after its program was ended, as it
/// says in `initialize`.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Caps {
    /// `agentCapabilities.loadSession`.
    pub load: bool,
    /// `agentCapabilities.sessionCapabilities.resume`.
    pub resume: bool,
    /// `agentCapabilities.promptCapabilities.image`: a prompt may hold pictures.
    pub image: bool,
}

impl Caps {
    fn read(info: &Value) -> Self {
        let caps = info.get("agentCapabilities");
        Self {
            load: caps
                .and_then(|c| c.get("loadSession"))
                .and_then(Value::as_bool)
                == Some(true),
            resume: caps
                .and_then(|c| c.pointer("/sessionCapabilities/resume"))
                .is_some_and(|v| !v.is_null()),
            image: caps
                .and_then(|c| c.pointer("/promptCapabilities/image"))
                .and_then(Value::as_bool)
                == Some(true),
        }
    }

    /// Whether a stopped session can be taken back at all.
    pub fn any(self) -> bool {
        self.load || self.resume
    }
}

/// A session whose program was ended on purpose (the user pressed stop), so
/// the next turn can ask the agent to take it back.
#[derive(Debug, Clone)]
pub(super) struct Parked {
    pub session_id: String,
    pub models: Vec<String>,
    pub model: Option<String>,
    pub model_option: Option<String>,
}

/// A started agent with its session.
pub(super) struct Started {
    pub peer: Peer,
    pub session_id: String,
    pub probe: Probe,
    pub caps: Caps,
    /// The session is an earlier one taken back: the agent remembers it.
    pub resumed: bool,
    /// The mode the session is in, if the agent said one (see `modes`).
    pub mode: Option<String>,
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

/// "The agent ended without answering", with the end of its stderr when it has one.
pub(super) fn gone_text(tail: &str) -> String {
    if tail.is_empty() {
        coded("agent_gone", &[])
    } else {
        coded("agent_gone_tail", &[("tail", tail)])
    }
}

fn failure(e: CallError) -> Failure {
    match e {
        CallError::Rpc(e) if needs_login(&e) => Failure::Login,
        CallError::Rpc(e) => Failure::Failed(coded("agent_error", &[("why", &e.message)])),
        CallError::Gone(tail) => Failure::Failed(gone_text(&tail)),
        CallError::Slow => Failure::Failed(coded("agent_slow", &[])),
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

/// Start the program and open a session in `cwd`. Level C: the agent may
/// not read or write files or run terminals through us.
pub(super) async fn start(
    spec: &AgentSpec,
    cwd: &std::path::Path,
    wait: Duration,
) -> Result<Started, Failure> {
    start_with(spec, cwd, wait, None, None, None).await
}

/// [`start`], sending `meta` as the `_meta` of `session/new` and `mcp` as the
/// MCP server the agent may use.
pub(super) async fn start_with(
    spec: &AgentSpec,
    cwd: &std::path::Path,
    wait: Duration,
    meta: Option<Value>,
    parked: Option<&Parked>,
    mcp: Option<&Value>,
) -> Result<Started, Failure> {
    start_as(spec, cwd, wait, (meta, parked, mcp), false).await
}

/// [`start`] for the connection test: the client says it offers `fs` and
/// `terminal`, to see whether the agent uses them (level A).
pub(super) async fn start_measured(
    spec: &AgentSpec,
    cwd: &std::path::Path,
    wait: Duration,
) -> Result<Started, Failure> {
    start_as(spec, cwd, wait, (None, None, None), true).await
}

/// Start with `client`: whether `fs` and `terminal` are offered to the agent.
pub(super) async fn start_as(
    spec: &AgentSpec,
    cwd: &std::path::Path,
    wait: Duration,
    (meta, parked, mcp): (Option<Value>, Option<&Parked>, Option<&Value>),
    client: bool,
) -> Result<Started, Failure> {
    let mut peer = Peer::spawn(&spec.command, cwd, &super::env::for_kind(&spec.kind))
        .await
        .map_err(|e| match e {
            super::wire::SpawnError::Missing => Failure::Missing,
            super::wire::SpawnError::Other(m) => Failure::Failed(m),
        })?;
    match open(
        &mut peer,
        cwd,
        wait,
        (meta, mcp, &spec.kind, client),
        parked,
    )
    .await
    {
        Ok(opened) => Ok(Started {
            peer,
            session_id: opened.session_id,
            probe: opened.probe,
            caps: opened.caps,
            resumed: opened.resumed,
            mode: opened.mode,
        }),
        Err(f) => {
            peer.kill().await;
            Err(f)
        }
    }
}

struct Opened {
    session_id: String,
    probe: Probe,
    caps: Caps,
    resumed: bool,
    mode: Option<String>,
}

/// Take a parked session back with `session/resume` (when the agent offers
/// it) or `session/load`. `None` if the agent offers neither or refuses.
async fn take_back(
    peer: &mut Peer,
    cwd: &std::path::Path,
    wait: Duration,
    caps: Caps,
    parked: &Parked,
    servers: Value,
) -> Option<Value> {
    let method = if caps.resume {
        "session/resume"
    } else if caps.load {
        "session/load"
    } else {
        return None;
    };
    let params = json!({
        "sessionId": parked.session_id,
        "cwd": cwd.to_string_lossy(),
        "mcpServers": servers,
    });
    call(peer, method, params, wait).await.ok()
}

async fn open(
    peer: &mut Peer,
    cwd: &std::path::Path,
    wait: Duration,
    (meta, mcp, kind, client): (Option<Value>, Option<&Value>, &str, bool),
    parked: Option<&Parked>,
) -> Result<Opened, Failure> {
    let servers = json!(mcp.into_iter().collect::<Vec<_>>());
    let init = json!({
        "protocolVersion": 1,
        "clientCapabilities": {
            "fs": { "readTextFile": client, "writeTextFile": client },
            "terminal": client,
        },
        "clientInfo": { "name": "anybot", "title": "AnyBot", "version": "0.1.0" },
    });
    let info = call(peer, "initialize", init, wait)
        .await
        .map_err(failure)?;
    let caps = Caps::read(&info);
    if let Some(parked) = parked
        && let Some(back) = take_back(peer, cwd, wait, caps, parked, servers.clone()).await
    {
        let mode = super::modes::apply(peer, &parked.session_id, &back, kind, wait).await;
        let (models, current_model, model_option) = read_models(&back);
        let keep =
            |new: Vec<String>, old: &[String]| if new.is_empty() { old.to_vec() } else { new };
        let probe = Probe {
            agent: agent_label(&info),
            models: keep(models, &parked.models),
            current_model: current_model.or_else(|| parked.model.clone()),
            model_option: model_option.or_else(|| parked.model_option.clone()),
            level: Level::read(&info),
        };
        return Ok(Opened {
            session_id: parked.session_id.clone(),
            probe,
            caps,
            resumed: true,
            mode,
        });
    }
    let mut new = json!({ "cwd": cwd.to_string_lossy(), "mcpServers": servers });
    if let Some(meta) = meta {
        new["_meta"] = meta;
    }
    let made = new_session(peer, &info, new, wait).await?;
    let Some(session_id) = made.get("sessionId").and_then(Value::as_str) else {
        return Err(Failure::Failed(coded("agent_no_session", &[])));
    };
    let mode = super::modes::apply(peer, session_id, &made, kind, wait).await;
    let (models, current_model, model_option) = read_models(&made);
    let probe = Probe {
        agent: agent_label(&info),
        models,
        current_model,
        model_option,
        level: Level::read(&info),
    };
    Ok(Opened {
        session_id: session_id.to_owned(),
        probe,
        caps,
        resumed: false,
        mode,
    })
}

/// Send a request and say whether the agent answered it without an error.
pub(super) async fn request_ok(
    peer: &mut Peer,
    method: &str,
    params: Value,
    wait: Duration,
) -> bool {
    call(peer, method, params, wait).await.is_ok()
}

/// The most `authenticate` is waited for: a login that is already done answers at once, one that needs the person
/// (a browser page to approve) cannot be finished by AnyBot, so the person is told to sign in instead of waiting minutes.
const AUTH_WAIT: Duration = Duration::from_secs(8);

fn auth_wait(wait: Duration) -> Duration {
    wait.min(AUTH_WAIT)
}

/// `session/new`; when the agent wants a login first, `authenticate` is
/// called once with a method that needs no one at the keyboard, then it is
/// tried again.
async fn new_session(
    peer: &mut Peer,
    info: &Value,
    new: Value,
    wait: Duration,
) -> Result<Value, Failure> {
    match call(peer, "session/new", new.clone(), wait).await {
        Err(CallError::Rpc(e)) if needs_login(&e) => {
            let method = super::auth::pick(info).ok_or(Failure::Login)?;
            let by = json!({ "methodId": method });
            call(peer, "authenticate", by, auth_wait(wait))
                .await
                .map_err(|_| Failure::Login)?;
            call(peer, "session/new", new, wait).await.map_err(failure)
        }
        other => other.map_err(failure),
    }
}

/// Wait until the agent has listed its `/` commands (it does so on its own, right after the start), at most `wait`.
pub(super) async fn wait_commands(peer: &mut Peer, wait: Duration) {
    let listed = async {
        while peer.commands.is_none() {
            match peer.recv().await {
                Incoming::Request { id, method, .. } => {
                    let _ = super::turn::refuse(peer, id, &method).await;
                }
                Incoming::Closed => return,
                _ => {}
            }
        }
    };
    let _ = timeout(wait, listed).await;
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

#[cfg(test)]
#[path = "handshake_tests.rs"]
mod tests;
