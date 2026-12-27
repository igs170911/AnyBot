//! The child process and the JSON-RPC lines that go in and out of it.

use anybot_core::coded;
use std::io;
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::mpsc;

use super::command::split;

/// Environment variables that would make an agent use a pay-per-use key
/// instead of the user's subscription login; they are removed from the child.
const KEY_VARS: [&str; 7] = [
    "ANTHROPIC_API_KEY",
    "OPENAI_API_KEY",
    "GEMINI_API_KEY",
    "GOOGLE_API_KEY",
    "XAI_API_KEY",
    "CURSOR_API_KEY",
    "OPENROUTER_API_KEY",
];

/// How long to wait, once the program's output closed, for the rest of stderr.
const STDERR_SETTLE: Duration = Duration::from_millis(500);

/// How much of the end of stderr is kept for error messages.
const STDERR_KEEP: usize = 4096;

/// An error object of a JSON-RPC reply.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct RpcError {
    pub code: i64,
    pub message: String,
}

/// One message from the agent.
#[derive(Debug)]
pub(super) enum Incoming {
    /// A notification such as `session/update`.
    Notification { method: String, params: Value },
    /// A request the agent expects an answer to.
    Request {
        id: Value,
        method: String,
        params: Value,
    },
    /// The answer to a request of ours.
    Response {
        id: u64,
        result: Result<Value, RpcError>,
    },
    /// The agent closed its output (it exited).
    Closed,
}

/// Why starting the program failed.
#[derive(Debug)]
pub(super) enum SpawnError {
    /// There is no such program.
    Missing,
    /// Anything else, in words.
    Other(String),
}

/// A running agent program.
pub(super) struct Peer {
    child: Child,
    stdin: ChildStdin,
    rx: mpsc::Receiver<Incoming>,
    stderr: Arc<Mutex<Vec<u8>>>,
    pid: Option<u32>,
    next_id: u64,
    /// The agent's own `/` commands as it last listed them; `None` until it did.
    pub commands: Option<Vec<super::AgentCommand>>,
}

fn parse(line: &str) -> Option<Incoming> {
    let v: Value = serde_json::from_str(line).ok()?;
    let method = v.get("method").and_then(Value::as_str).map(str::to_owned);
    let id = v.get("id").cloned().filter(|i| !i.is_null());
    match (method, id) {
        (Some(method), Some(id)) => Some(Incoming::Request {
            id,
            method,
            params: v.get("params").cloned().unwrap_or(Value::Null),
        }),
        (Some(method), None) => Some(Incoming::Notification {
            method,
            params: v.get("params").cloned().unwrap_or(Value::Null),
        }),
        (None, Some(id)) => {
            let result = match v.get("error") {
                Some(e) => Err(RpcError {
                    code: e.get("code").and_then(Value::as_i64).unwrap_or(0),
                    message: e
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                }),
                None => Ok(v.get("result").cloned().unwrap_or(Value::Null)),
            };
            Some(Incoming::Response {
                id: id.as_u64()?,
                result,
            })
        }
        (None, None) => None,
    }
}

fn keep_tail(buf: &mut Vec<u8>, more: &[u8]) {
    buf.extend_from_slice(more);
    if buf.len() > STDERR_KEEP {
        let cut = buf.len() - STDERR_KEEP;
        buf.drain(..cut);
    }
}

impl Peer {
    /// Start `command_line` in `cwd` (created if missing) with its own
    /// process group and without the key variables; `env` is set on top of
    /// the inherited variables.
    pub(super) async fn spawn(
        command_line: &str,
        cwd: &Path,
        env: &[(&'static str, String)],
    ) -> Result<Self, SpawnError> {
        let words = split(command_line);
        let Some((program, args)) = words.split_first() else {
            return Err(SpawnError::Missing);
        };
        tokio::fs::create_dir_all(cwd)
            .await
            .map_err(|e| SpawnError::Other(coded("agent_workdir", &[("why", &e.to_string())])))?;
        let mut cmd = Command::new(super::startable::startable(program).await);
        cmd.args(args)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        own_group(&mut cmd);
        for var in KEY_VARS {
            cmd.env_remove(var);
        }
        for (k, v) in env {
            cmd.env(k, v);
        }
        let mut child = cmd.spawn().map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => SpawnError::Missing,
            _ => SpawnError::Other(coded("agent_spawn", &[("why", &e.to_string())])),
        })?;
        let (Some(stdin), Some(stdout), Some(mut err)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            return Err(SpawnError::Other(coded("agent_stdio", &[])));
        };
        let stderr = Arc::new(Mutex::new(Vec::new()));
        let tail = stderr.clone();
        let err_done = tokio::spawn(async move {
            let mut chunk = [0u8; 1024];
            while let Ok(n) = err.read(&mut chunk).await {
                if n == 0 {
                    break;
                }
                if let Ok(mut b) = tail.lock() {
                    keep_tail(&mut b, &chunk[..n]);
                }
            }
        });
        let (tx, rx) = mpsc::channel(64);
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if let Some(msg) = parse(&line)
                    && tx.send(msg).await.is_err()
                {
                    return;
                }
            }
            // stdout and stderr close together when the program ends; let the
            // last of stderr arrive first, so "it ended" comes with the reason.
            let _ = tokio::time::timeout(STDERR_SETTLE, err_done).await;
            let _ = tx.send(Incoming::Closed).await;
        });
        Ok(Self {
            pid: child.id(),
            child,
            stdin,
            rx,
            stderr,
            next_id: 1,
            commands: None,
        })
    }

    /// Whether the program has not exited yet.
    pub(super) fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// The last bytes of stderr, as text.
    pub(super) fn stderr_tail(&self) -> String {
        let bytes = self.stderr.lock().map(|b| b.clone()).unwrap_or_default();
        String::from_utf8_lossy(&bytes).trim().to_owned()
    }

    async fn write(&mut self, v: &Value) -> io::Result<()> {
        let mut line = v.to_string();
        line.push('\n');
        self.stdin.write_all(line.as_bytes()).await?;
        self.stdin.flush().await
    }

    /// Send a request; returns its id.
    pub(super) async fn request(&mut self, method: &str, params: Value) -> io::Result<u64> {
        let id = self.next_id;
        self.next_id += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        self.write(&msg).await?;
        Ok(id)
    }

    /// Send a notification.
    pub(super) async fn notify(&mut self, method: &str, params: Value) -> io::Result<()> {
        self.write(&json!({ "jsonrpc": "2.0", "method": method, "params": params }))
            .await
    }

    /// Answer a request of the agent with a result.
    pub(super) async fn reply(&mut self, id: Value, result: Value) -> io::Result<()> {
        self.write(&json!({ "jsonrpc": "2.0", "id": id, "result": result }))
            .await
    }

    /// Answer a request of the agent with an error.
    pub(super) async fn reply_error(
        &mut self,
        id: Value,
        code: i64,
        message: &str,
    ) -> io::Result<()> {
        let error = json!({ "code": code, "message": message });
        self.write(&json!({ "jsonrpc": "2.0", "id": id, "error": error }))
            .await
    }

    /// The next message; [`Incoming::Closed`] once the program is gone.
    pub(super) async fn recv(&mut self) -> Incoming {
        let msg = self.rx.recv().await.unwrap_or(Incoming::Closed);
        if let Incoming::Notification { params, .. } = &msg
            && let Some(list) = super::commands::read(&params["update"])
        {
            self.commands = Some(list);
        }
        msg
    }

    /// End the program and everything it started, and wait for it.
    pub(super) async fn kill(&mut self) {
        kill_group(self.pid.take());
        let _ = self.child.start_kill();
        let _ = tokio::time::timeout(Duration::from_secs(2), self.child.wait()).await;
    }
}

/// The program leads its own group, so ending the group reaches all it starts.
#[cfg(unix)]
fn own_group(cmd: &mut Command) {
    cmd.process_group(0);
}

/// Windows: there are no groups ([`kill_group`] ends the tree); the program gets no window.
#[cfg(not(unix))]
fn own_group(cmd: &mut Command) {
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
}

/// End the program `pid` and all below it.
#[cfg(not(unix))]
fn kill_group(pid: Option<u32>) {
    if let Some(pid) = pid {
        let _ = std::process::Command::new("taskkill")
            .args(["/T", "/F", "/PID", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// Send KILL to the process group led by `pid` (the program is its own
/// group leader, so this reaches what it started too).
#[cfg(unix)]
fn kill_group(pid: Option<u32>) {
    if let Some(pid) = pid {
        let _ = std::process::Command::new("kill")
            .args(["-KILL", "--", &format!("-{pid}")])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            kill_group(self.pid);
        }
    }
}

#[cfg(test)]
#[path = "wire_tests.rs"]
mod tests;
