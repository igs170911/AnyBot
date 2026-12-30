//! External agents: programs on this computer that speak the Agent Client
//! Protocol, used here for chatting only (level C).

mod auth;
#[cfg(test)]
mod bug_props_tests;
mod client;
mod command;
mod commands;
mod env;
mod handshake;
mod host;
mod internal;
mod lean;
mod level;
mod live;
mod mcp;
mod modes;
mod offer;
mod permission;
mod plan;
mod plan_parse;
mod pool;
mod prompt;
mod sandbox;
mod serve;
mod startable;
mod turn;
mod wire;

use anybot_core::coded;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::json;
use tokio::sync::mpsc;

use crate::error::{ErrorKind, ProviderError};
use crate::timeouts::Timeouts;
use crate::types::{Event, Request};
pub use commands::AgentCommand;
pub use handshake::Probe;
pub use host::{Acting, FileEdit, HostCall, HostLink, PermissionAsk, ToolImage, ToolReply};
pub use level::Level;
use live::Live;
pub use permission::is_own_tool;
pub use plan::{Plan, PlanRow};
pub use pool::AcpPool;

/// Whether a request offers AnyBot's tools, and whether the agent may be
/// told that `fs` and `terminal` are done by AnyBot too.
/// Sorted names of the tools `req` lends over MCP (none without a host).
fn lent_names(req: &Request) -> Vec<String> {
    if req.host.is_none() {
        return Vec::new();
    }
    let mut names: Vec<String> = req.tools.iter().map(|t| t.name.clone()).collect();
    names.sort();
    names
}

fn tools_of(req: &Request) -> (bool, bool) {
    let names: Vec<String> = req.tools.iter().map(|t| t.name.clone()).collect();
    (
        req.host.is_some(),
        req.host.is_some() && client::usable(&names),
    )
}

/// The model id every agent has: whatever it starts with.
pub const DEFAULT_MODEL: &str = "default";

/// How to start one agent and how to talk about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentSpec {
    /// Tells this service apart from others in the pool.
    pub key: String,
    /// Name shown to the user, e.g. `Claude Code`.
    pub name: String,
    /// The whole start command line.
    pub command: String,
    /// What to run on the host to sign in.
    pub login: String,
    /// Which kind of agent (`claude`, `codex`…), as in `anybot_core::AGENTS`.
    pub kind: String,
}

/// Why an agent could not be started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// The program is not installed.
    Missing,
    /// The agent is not signed in.
    Login,
    /// Anything else, in words.
    Failed(String),
}

impl AgentSpec {
    /// The program name, for messages; `npx` says what brings it.
    fn program(&self) -> String {
        let name = command::split(&self.command).into_iter().next();
        match name.unwrap_or_default() {
            n if matches!(n.as_str(), "npx" | "npx.cmd") => format!("{n} (Node.js)"),
            n => n,
        }
    }

    /// The error a chat shows for `f`.
    pub fn error(&self, f: Failure) -> ProviderError {
        match f {
            Failure::Missing => ProviderError {
                kind: ErrorKind::Unreachable,
                message: coded("agent_missing", &[("program", &self.program())]),
            },
            Failure::Login => turn::login_error(self),
            Failure::Failed(message) => ProviderError {
                kind: ErrorKind::Other,
                message,
            },
        }
    }
}

/// An external agent as a model service. Cheap to clone.
#[derive(Debug, Clone)]
pub struct Acp {
    spec: AgentSpec,
    /// Folder holding one empty working folder per conversation.
    dir: PathBuf,
    pool: AcpPool,
    wait: Duration,
}

impl Acp {
    /// A client for `spec`. Working folders are made under `dir`; running
    /// programs are kept in `pool`; the start-up steps wait at most
    /// `timeouts.first_token`. A relative `dir` is made absolute, because
    /// agents refuse a relative working folder.
    pub fn new(spec: AgentSpec, dir: PathBuf, pool: AcpPool, timeouts: Timeouts) -> Self {
        let dir = std::path::absolute(&dir).unwrap_or(dir);
        Self {
            spec,
            dir,
            pool,
            wait: timeouts.first_token,
        }
    }

    /// Start the agent, open a session and ask what it offers; the program
    /// is ended again afterwards.
    pub async fn probe(&self) -> Result<Probe, Failure> {
        let cwd = self.dir.join("_probe");
        let mut started = handshake::start(&self.spec, &cwd, self.wait).await?;
        started.peer.kill().await;
        Ok(started.probe)
    }

    /// The text of an error for `f`, as a chat would show it.
    pub fn error(&self, f: Failure) -> ProviderError {
        self.spec.error(f)
    }

    /// The full test: start, open a session, send `text` and wait for the
    /// answer to finish. The program is ended afterwards.
    pub async fn check(&self, text: &str) -> Result<Probe, Failure> {
        let cwd = self.dir.join("_probe");
        let started = handshake::start_measured(&self.spec, &cwd, self.wait).await?;
        let mut probe = started.probe.clone();
        let mut live = Live::new(started, cwd);
        let (tx, mut rx) = mpsc::channel(32);
        let run = async {
            let said = [json!({ "type": "text", "text": text })];
            let ended = turn::run(&mut live, &self.spec, &said, &tx, self.pool.idle(), None).await;
            drop(tx);
            ended
        };
        let listen = async {
            let mut last = None;
            while let Some(e) = rx.recv().await {
                match e {
                    Event::Notice { text } => {
                        return Some(Event::Error {
                            kind: ErrorKind::Other,
                            message: text,
                        });
                    }
                    e => last = Some(e),
                }
            }
            last
        };
        let (_, last) = tokio::join!(run, listen);
        live.peer.kill().await;
        probe.level = probe.level.measured(live.client_used);
        match last {
            Some(Event::Done { .. }) => Ok(probe),
            Some(Event::Error {
                kind: ErrorKind::AuthInvalid,
                ..
            }) => Err(Failure::Login),
            Some(Event::Error { message, .. }) => Err(Failure::Failed(message)),
            _ => Err(Failure::Failed(coded("agent_no_answer", &[]))),
        }
    }

    /// The model ids offered: `default` first, then what the agent lists.
    pub async fn list_models(&self) -> Result<Vec<String>, ProviderError> {
        let probe = self.probe().await.map_err(|f| self.spec.error(f))?;
        let mut all = vec![DEFAULT_MODEL.to_owned()];
        all.extend(probe.models.into_iter().filter(|m| m != DEFAULT_MODEL));
        Ok(all)
    }

    /// Ask the agent. With `req.session` the program and session are kept
    /// for the next call; without, they end with this answer.
    pub fn chat(&self, req: &Request) -> mpsc::Receiver<Event> {
        let (tx, rx) = mpsc::channel(32);
        let me = self.clone();
        let req = req.clone();
        tokio::spawn(async move {
            if let Err(e) = me.answer(&req, &tx).await {
                let _ = tx.send(Event::error(e)).await;
            }
        });
        rx
    }

    fn cwd(&self, session: Option<&str>) -> PathBuf {
        let name: String = session
            .unwrap_or("_once")
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.dir.join(name)
    }

    /// Where the agent works for `req`: the folder it names (made if need be),
    /// else the agent's own folder for the conversation.
    fn place(&self, req: &Request) -> PathBuf {
        let cwd = req
            .cwd
            .clone()
            .unwrap_or_else(|| self.cwd(req.session.as_deref()));
        let _ = std::fs::create_dir_all(&cwd);
        cwd
    }

    async fn answer(&self, req: &Request, tx: &mpsc::Sender<Event>) -> Result<(), ProviderError> {
        let key = req
            .session
            .as_ref()
            .map(|s| format!("{}|{}|{s}", self.spec.key, self.spec.command));
        let cwd = self.place(req);
        let slot = match key.as_deref().and_then(|k| self.pool.get(k)) {
            Some(slot) => slot,
            None => {
                let parked = key.as_deref().and_then(|k| self.pool.take_parked(k));
                let live = self.start_live(&cwd, parked.as_ref(), req).await?;
                match &key {
                    Some(k) => self.pool.put(k, live),
                    None => std::sync::Arc::new(tokio::sync::Mutex::new(live)),
                }
            }
        };
        let mut live = slot.lock().await;
        if !live.peer.alive() && live.primed {
            // The program died between turns: start over in this slot.
            *live = self.start_live(&cwd, None, req).await?;
        }
        let names = lent_names(req);
        self.restart_if_stale(&mut live, &cwd, &names, req).await?;
        self.choose_model(&mut live, &req.model, tx).await;
        self.tell_sandbox(&mut live, tx).await;
        let prompt = self.prompt_for(&mut live, &names, req).await?;
        live.offered = req.tools.iter().map(|t| t.name.clone()).collect();
        if let (Some(host), Some(mcp)) = (&req.host, &live.mcp) {
            mcp.lend(req.tools.clone(), host.clone());
        }
        let ended = turn::run(
            &mut live,
            &self.spec,
            &prompt,
            tx,
            self.pool.idle(),
            req.host.as_ref(),
        )
        .await;
        if let Some(mcp) = &live.mcp {
            mcp.withdraw();
        }
        live.last = tokio::time::Instant::now();
        self.keep_commands(&live);
        if !ended.keep || key.is_none() {
            live.peer.kill().await;
            if let Some(k) = &key {
                self.pool.remove(k);
                if ended.stopped && live.caps.any() {
                    self.pool.park(k, live.parked());
                }
            }
        }
        Ok(())
    }

    /// Start a program with a session: the `parked` one taken back when the
    /// agent allows, else a new one. When `req` lends a host, its tools are
    /// offered to the agent over MCP.
    /// Start the agent's session again when it no longer fits the turn: it
    /// is in another folder than the turn asks for (the Bot's work folder
    /// changed, or the session began before work folders were used), or a
    /// tool was added or taken away (the agent only reads the list when a
    /// session starts). The talk is taken back if the agent can, else the
    /// history is sent again.
    async fn restart_if_stale(
        &self,
        live: &mut Live,
        cwd: &std::path::Path,
        names: &[String],
        req: &Request,
    ) -> Result<(), ProviderError> {
        let tools_changed = live.mcp.is_some() && live.primed && names != live.listed;
        if live.cwd == cwd && !tools_changed {
            return Ok(());
        }
        let parked = live.caps.any().then(|| live.parked());
        live.peer.kill().await;
        *live = self.start_live(cwd, parked.as_ref(), req).await?;
        Ok(())
    }

    async fn start_live(
        &self,
        cwd: &std::path::Path,
        parked: Option<&handshake::Parked>,
        req: &Request,
    ) -> Result<Live, ProviderError> {
        let (tools, client) = tools_of(req);
        let mcp = if tools {
            mcp::McpServer::start(req.tools.clone()).await.ok()
        } else {
            None
        };
        let entry = mcp.as_ref().map(mcp::McpServer::entry);
        let started = handshake::start_as(
            &self.spec,
            cwd,
            self.wait,
            (lean::meta(&self.spec.kind, req), parked, entry.as_ref()),
            client,
        )
        .await
        .map_err(|f| self.spec.error(f))?;
        let kind = self.spec.kind.as_str();
        let confined = modes::confines(kind, started.mode.as_deref()) && sandbox::starts(kind);
        let mut live = Live::new(started, cwd.to_path_buf());
        live.mcp = mcp;
        live.listed = lent_names(req);
        live.confined = confined;
        live.in_work = req.cwd.is_some();
        Ok(live)
    }

    /// Switch the session to `model` if it differs and the agent offers it;
    /// on failure keep the current one and say so.
    /// Tells the person once per session that this agent's sandbox does not
    /// start here, and where to allow it.
    async fn tell_sandbox(&self, live: &mut Live, tx: &mpsc::Sender<Event>) {
        if live.sandbox_told {
            return;
        }
        live.sandbox_told = true;
        if let Some(text) = sandbox::blocked_notice(&self.spec.kind, &self.spec.name) {
            let _ = tx.send(Event::Notice { text }).await;
        }
    }

    async fn choose_model(&self, live: &mut Live, model: &str, tx: &mpsc::Sender<Event>) {
        if model == DEFAULT_MODEL || live.model.as_deref() == Some(model) || live.models.is_empty()
        {
            return;
        }
        let ok = live.models.iter().any(|m| m == model)
            && handshake::set_model(
                &mut live.peer,
                &live.session_id,
                live.model_option.as_deref(),
                model,
                self.wait,
            )
            .await;
        if ok {
            live.model = Some(model.to_owned());
        } else {
            let text = coded("agent_model_unchanged", &[("model", model)]);
            let _ = tx.send(Event::Note { text }).await;
        }
    }
}
