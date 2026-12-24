//! One long `cua-driver mcp` conversation (stdio, JSON-RPC lines). The element
//! tokens the driver hands out are only valid inside the one process that made
//! them, so every call goes through this connection and it is opened again only
//! when the process has died or stopped answering. The driver's own usage
//! reports are turned off once when it is made, not on every re-open (#A).

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::Mutex;

use crate::backend::{Error, Result};

/// How long one call may take before the driver counts as stuck.
const CALL_TIMEOUT: Duration = Duration::from_secs(40);
/// Most call timings kept in memory when nobody drains them (prevents unbounded growth on a long-running host).
const MAX_LOG: usize = 256;

/// The identity of the hand's app on a Mac (`hand_service/app.rs` in the server makes it).
const HOST_BUNDLE_ID: &str = "com.anybot.hand";

/// The driver's arguments for a conversation. On a Mac it is told to run on its own and to
/// count the permissions as `AnyBot Hand.app`'s: without `--direct` it looks for the resident
/// program of its own app, which AnyBot does not install.
fn serve_args(mac: bool) -> Vec<&'static str> {
    let mut args = vec!["mcp"];
    if mac {
        args.extend(["--direct", "--embedded", "--host-bundle-id", HOST_BUNDLE_ID]);
    }
    args
}

/// What a tool call gave back.
#[derive(Debug, Clone, Default)]
pub struct Out {
    /// The text the driver wrote for people.
    pub text: String,
    /// The structured result (`Null` when there is none).
    pub data: Value,
}

struct Conn {
    child: Child,
    stdin: ChildStdin,
    lines: tokio::io::Lines<BufReader<ChildStdout>>,
    next: u64,
}

/// The driver process and the connection to it, opened when first needed.
pub struct Cua {
    exe: PathBuf,
    /// Variables to start the driver with, for a program that was not started from the desktop (#514).
    env: Vec<(String, String)>,
    conn: Mutex<Option<Conn>>,
    /// Whether the driver's own usage reports were turned off (once, #A).
    telemetry: Mutex<bool>,
    /// The tools called since the log was last taken (#514: shows what the driver was used for).
    /// Shared with a [`Cua::twin`], so the log shows both.
    log: std::sync::Arc<std::sync::Mutex<Vec<(String, u64)>>>,
}

fn failed(why: impl std::fmt::Display) -> Error {
    Error::Failed(format!("cua-driver: {why}"))
}

impl Cua {
    /// `exe` is the driver's program; nothing is started yet.
    pub fn new(exe: PathBuf) -> Self {
        Self {
            exe,
            env: Vec::new(),
            conn: Mutex::new(None),
            telemetry: Mutex::new(false),
            log: std::sync::Arc::default(),
        }
    }

    /// A second conversation with its own driver process, for reads made at the same time as this one's (#698: the
    /// windows behind the one in front are read while it is); calls are logged with this one's.
    pub(crate) fn twin(&self) -> Self {
        Self {
            exe: self.exe.clone(),
            env: self.env.clone(),
            conn: Mutex::new(None),
            // turned off by this one already: the program is not run once more for it
            telemetry: Mutex::new(self.telemetry.try_lock().is_ok_and(|off| *off)),
            log: self.log.clone(),
        }
    }

    /// Turn the driver's own usage reports off, best effort, before any
    /// conversation starts (`open()` does not repeat it, #A).
    async fn disable_telemetry(exe: &Path) {
        let _ = Command::new(exe)
            .args(["telemetry", "disable"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await;
    }

    /// Start the driver with these variables as well (where the desktop is); an empty value removes one.
    #[must_use]
    pub fn with_env(mut self, env: Vec<(String, String)>) -> Self {
        self.env = env;
        self
    }

    /// A variable the driver is started with (where its desktop's buses are), when one is given and not emptied.
    #[cfg(target_os = "linux")]
    pub(crate) fn env_value(&self, key: &str) -> Option<String> {
        self.env
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .filter(|v| !v.is_empty())
    }

    /// The names of the tools called, and how many milliseconds each took, since the last time this was asked.
    pub fn take_calls(&self) -> Vec<(String, u64)> {
        std::mem::take(
            &mut *self
                .log
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }

    /// The driver's program.
    pub fn exe(&self) -> &Path {
        &self.exe
    }

    async fn open(&self) -> Result<Conn> {
        // the driver's own usage reports are off once; a re-open does not repeat it (#A)
        if !*self.telemetry.lock().await {
            Self::disable_telemetry(&self.exe).await;
            *self.telemetry.lock().await = true;
        }
        let mut command = Command::new(&self.exe);
        command
            .args(serve_args(cfg!(target_os = "macos")))
            // native Wayland windows are listed only with this; the driver's own flag, not ours
            .env("CUA_DRIVER_RS_ENABLE_WAYLAND", "1")
            .env("CUA_DRIVER_NO_MODIFY_PATH", "1");
        // an empty value takes the variable away (another session's Wayland the driver must not use)
        for (k, v) in &self.env {
            if v.is_empty() {
                command.env_remove(k);
            } else {
                command.env(k, v);
            }
        }
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(failed)?;
        let stdin = child.stdin.take().ok_or_else(|| failed("no stdin"))?;
        let stdout = child.stdout.take().ok_or_else(|| failed("no stdout"))?;
        let mut conn = Conn {
            child,
            stdin,
            lines: BufReader::new(stdout).lines(),
            next: 0,
        };
        let init = json!({"protocolVersion": "2024-11-05", "capabilities": {},
            "clientInfo": {"name": "anybot", "version": "0"}});
        Self::rpc(&mut conn, "initialize", init).await?;
        let note = json!({"jsonrpc": "2.0", "method": "notifications/initialized", "params": {}});
        write_line(&mut conn.stdin, &note).await?;
        Ok(conn)
    }

    async fn rpc(conn: &mut Conn, method: &str, params: Value) -> Result<Value> {
        conn.next += 1;
        let id = conn.next;
        let msg = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        write_line(&mut conn.stdin, &msg).await?;
        let wait = async {
            loop {
                let line = conn.lines.next_line().await.map_err(failed)?;
                let line = line.ok_or_else(|| failed("the process ended"))?;
                let Ok(v) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                if v.get("id").and_then(Value::as_u64) == Some(id) {
                    return Ok(v);
                }
            }
        };
        let v: Value = tokio::time::timeout(CALL_TIMEOUT, wait)
            .await
            .map_err(|_| failed("no answer"))??;
        if let Some(e) = v.get("error") {
            let why = e.get("message").and_then(Value::as_str).unwrap_or("error");
            return Err(failed(why));
        }
        Ok(v.get("result").cloned().unwrap_or(Value::Null))
    }

    /// Call one tool. A refusal by the driver is an `Err` with its reason; a broken
    /// connection is dropped so the next call starts the driver again.
    pub async fn call(&self, tool: &str, args: Value) -> Result<Out> {
        let started = std::time::Instant::now();
        let out = self.call_inner(tool, args).await;
        let ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let mut log = self
            .log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if log.len() >= MAX_LOG {
            log.remove(0);
        }
        log.push((tool.to_owned(), ms));
        out
    }

    async fn call_inner(&self, tool: &str, args: Value) -> Result<Out> {
        let mut guard = self.conn.lock().await;
        if guard.is_none() {
            *guard = Some(self.open().await?);
        }
        let Some(conn) = guard.as_mut() else {
            return Err(failed("not open"));
        };
        let res = Self::rpc(conn, "tools/call", json!({"name": tool, "arguments": args})).await;
        let res = match res {
            Ok(r) => r,
            Err(e) => {
                *guard = None;
                return Err(e);
            }
        };
        let text = res
            .get("content")
            .and_then(Value::as_array)
            .map(|c| {
                c.iter()
                    .filter_map(|p| p.get("text").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default();
        let data = res.get("structuredContent").cloned().unwrap_or(Value::Null);
        if res.get("isError").and_then(Value::as_bool) == Some(true) {
            return Err(failed(text.lines().next().unwrap_or("refused")));
        }
        Ok(Out { text, data })
    }

    /// Stop the driver (the next call starts it again).
    pub async fn close(&self) {
        if let Some(mut c) = self.conn.lock().await.take() {
            let _ = c.child.kill().await;
        }
    }
}

async fn write_line(stdin: &mut ChildStdin, v: &Value) -> Result<()> {
    let mut s = v.to_string();
    s.push('\n');
    stdin.write_all(s.as_bytes()).await.map_err(failed)?;
    stdin.flush().await.map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_a_mac_the_driver_runs_on_its_own_as_the_hand_app_and_elsewhere_it_is_plain() {
        assert_eq!(serve_args(false), ["mcp"]);
        assert_eq!(
            serve_args(true),
            [
                "mcp",
                "--direct",
                "--embedded",
                "--host-bundle-id",
                "com.anybot.hand"
            ]
        );
    }
}
