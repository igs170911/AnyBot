//! A small MCP server (Streamable HTTP) bound to 127.0.0.1 for
//! one session, so the agent can call AnyBot's tools. Only `initialize`,
//! `tools/list` and `tools/call` are needed; every call goes to the loop
//! through the turn's [`HostLink`], which runs it through the gate.
//!
//! Replies are plain JSON; a call that takes long is answered as a stream
//! that begins at once and says every now and then that it is still going
//! (INV-acp-4): Claude Code gives up on a call whose answer has not begun
//! after 60 seconds, and on one that says nothing for five minutes, while
//! asking another Bot takes many minutes.
//!
//! Why not a crate: the subset is three methods over plain JSON, and a
//! hand-written server avoids pulling in an HTTP server stack for it. The
//! one-time bearer token keeps other programs on this computer out.

use std::io;
use std::pin::pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use rand_core::{OsRng, RngCore};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

use super::host::{HostLink, ToolImage};
use crate::types::Tool;

/// The protocol version answered when the client names none.
const VERSION: &str = "2025-03-26";

/// How long an answer is waited for before it is given as a stream, and how
/// often the stream then says that the call is still going.
#[derive(Clone, Copy)]
struct Pace {
    begin: Duration,
    beat: Duration,
}

const PACE: Pace = Pace {
    begin: Duration::from_secs(10),
    beat: Duration::from_secs(15),
};

/// Largest request body taken, in bytes.
const MAX_BODY: usize = 4 * 1024 * 1024;

/// What the server offers: the tools to list, kept between turns because
/// agents read the list once when the session starts (Cursor, Claude Code),
/// and where calls go, only while a turn runs.
#[derive(Clone, Default)]
struct Turn {
    tools: Vec<Tool>,
    host: Option<HostLink>,
}

type Shared = Arc<Mutex<Turn>>;

/// A running server, ended when dropped.
pub(super) struct McpServer {
    port: u16,
    token: String,
    turn: Shared,
    task: JoinHandle<()>,
}

impl Drop for McpServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn token() -> String {
    let mut bytes = [0u8; 24];
    OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl McpServer {
    /// Listen on a random local port, listing `tools` from the start.
    pub(super) async fn start(tools: Vec<Tool>) -> io::Result<Self> {
        Self::paced(tools, PACE).await
    }

    async fn paced(tools: Vec<Tool>, pace: Pace) -> io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let port = listener.local_addr()?.port();
        let token = token();
        let turn: Shared = Arc::new(Mutex::new(Turn { tools, host: None }));
        let (t, s) = (token.clone(), turn.clone());
        let task = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(connection(stream, t.clone(), s.clone(), pace));
            }
        });
        Ok(Self {
            port,
            token,
            turn,
            task,
        })
    }

    /// The `mcpServers` entry for `session/new`.
    pub(super) fn entry(&self) -> Value {
        json!({
            "type": "http",
            "name": "anybot",
            "url": format!("http://127.0.0.1:{}/mcp", self.port),
            "headers": [{ "name": "Authorization", "value": format!("Bearer {}", self.token) }],
        })
    }

    /// Offer `tools` for the turn that is starting; calls go to `host`.
    pub(super) fn lend(&self, tools: Vec<Tool>, host: HostLink) {
        let mut slot = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        *slot = Turn {
            tools,
            host: Some(host),
        };
    }

    /// The turn is over: the tools stay listed, but no call runs until the
    /// next turn.
    pub(super) fn withdraw(&self) {
        let mut slot = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        slot.host = None;
    }
}

/// One HTTP request: method, path, the bearer value and the body.
struct Http {
    method: String,
    path: String,
    bearer: String,
    body: Vec<u8>,
    /// The client said `Connection: close`.
    close: bool,
    /// The client takes an answer as a stream of events.
    streams: bool,
}

async fn read_request(r: &mut BufReader<TcpStream>) -> Option<Http> {
    let mut line = String::new();
    r.read_line(&mut line).await.ok().filter(|n| *n > 0)?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_owned();
    let path = parts.next()?.to_owned();
    let (mut length, mut bearer) = (0usize, String::new());
    let (mut close, mut streams) = (false, false);
    loop {
        let mut h = String::new();
        r.read_line(&mut h).await.ok().filter(|n| *n > 0)?;
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        let (name, value) = h.split_once(':')?;
        let value = value.trim();
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.parse().ok()?,
            "authorization" => value
                .strip_prefix("Bearer ")
                .unwrap_or("")
                .clone_into(&mut bearer),
            "connection" => close = value.eq_ignore_ascii_case("close"),
            "accept" => streams = value.contains(EVENTS),
            _ => {}
        }
    }
    if length > MAX_BODY {
        return None;
    }
    let mut body = vec![0u8; length];
    r.read_exact(&mut body).await.ok()?;
    Some(Http {
        method,
        path,
        bearer,
        body,
        close,
        streams,
    })
}

/// The type of an answer given as a stream.
const EVENTS: &str = "text/event-stream";

/// What says that a call is still going: progress to a client that asked for
/// it (`progressToken`), else a comment that keeps the connection alive.
fn still_going(token: Option<&Value>, n: u64) -> String {
    match token {
        Some(token) => {
            let params = json!({ "progressToken": token, "progress": n });
            let note =
                json!({ "jsonrpc": "2.0", "method": "notifications/progress", "params": params });
            format!("event: message\ndata: {note}\n\n")
        }
        None => ": still going\n\n".to_owned(),
    }
}

/// Give the answer of `work` as a stream that begins now, and end the connection.
async fn stream(
    out: &mut TcpStream,
    work: impl Future<Output = Option<Value>>,
    token: Option<&Value>,
    beat: Duration,
) -> io::Result<()> {
    let mut work = pin!(work);
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {EVENTS}\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n"
    );
    let mut sent = out.write_all(head.as_bytes()).await;
    let mut n = 0;
    let answer = loop {
        // a client that went away does not end the call: the loop decides that
        tokio::select! {
            answer = &mut work => break answer,
            () = tokio::time::sleep(beat), if sent.is_ok() => {
                n += 1;
                sent = out.write_all(still_going(token, n).as_bytes()).await;
            }
        }
    };
    sent?;
    if let Some(answer) = answer {
        let last = format!("event: message\ndata: {answer}\n\n");
        out.write_all(last.as_bytes()).await?;
    }
    out.shutdown().await
}

/// Answer one message: as JSON when that is quick, else as a stream. `false`: the connection is over.
async fn answer(r: &mut BufReader<TcpStream>, req: &Http, turn: Turn, pace: Pace) -> bool {
    let mut work = pin!(handle(&req.body, turn));
    let done = if req.streams {
        tokio::time::timeout(pace.begin, &mut work).await.ok()
    } else {
        Some((&mut work).await)
    };
    let sent = match done {
        Some(Some(answer)) => respond(r, "200 OK", &answer.to_string()).await,
        Some(None) => respond(r, "202 Accepted", "").await,
        None => {
            let msg: Value = serde_json::from_slice(&req.body).unwrap_or_default();
            let token = msg.pointer("/params/_meta/progressToken");
            let _ = stream(r.get_mut(), work, token, pace.beat).await;
            return false;
        }
    };
    sent.is_ok()
}

async fn respond(r: &mut BufReader<TcpStream>, status: &str, body: &str) -> io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    let out = r.get_mut();
    out.write_all(head.as_bytes()).await?;
    out.write_all(body.as_bytes()).await?;
    out.flush().await
}

async fn connection(stream: TcpStream, token: String, turn: Shared, pace: Pace) {
    let mut r = BufReader::new(stream);
    while let Some(req) = read_request(&mut r).await {
        let refused = if req.bearer != token {
            Some("401 Unauthorized")
        } else if req.path != "/mcp" {
            Some("404 Not Found")
        } else if req.method != "POST" {
            Some("405 Method Not Allowed")
        } else {
            None
        };
        let open = if let Some(status) = refused {
            respond(&mut r, status, "{}").await.is_ok()
        } else {
            let current = turn.lock().unwrap_or_else(PoisonError::into_inner).clone();
            answer(&mut r, &req, current, pace).await
        };
        if !open || req.close {
            return;
        }
    }
}

fn error(id: &Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn listed(tool: &Tool) -> Value {
    json!({ "name": tool.name, "description": tool.description, "inputSchema": tool.parameters })
}

/// Answer one JSON-RPC message; `None` for a notification.
async fn handle(body: &[u8], turn: Turn) -> Option<Value> {
    let Ok(msg) = serde_json::from_slice::<Value>(body) else {
        return Some(error(&Value::Null, -32700, "parse error"));
    };
    let id = msg.get("id").cloned().filter(|i| !i.is_null())?;
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let result = match msg.get("method").and_then(Value::as_str) {
        Some("initialize") => {
            let version = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or(VERSION);
            json!({
                "protocolVersion": version,
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": { "name": "anybot", "version": "0.1.0" },
            })
        }
        Some("ping") => json!({}),
        Some("tools/list") => {
            json!({ "tools": turn.tools.iter().map(listed).collect::<Vec<_>>() })
        }
        Some("tools/call") => call(params, turn).await,
        _ => return Some(error(&id, -32601, "method not found")),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn tool_result(text: &str, is_error: bool, image: Option<&ToolImage>) -> Value {
    let mut content = vec![json!({ "type": "text", "text": text })];
    if let Some(img) = image {
        content.push(json!({
            "type": "image",
            "data": crate::base64::encode(&img.data),
            "mimeType": img.mime,
        }));
    }
    json!({ "content": content, "isError": is_error })
}

async fn call(params: Value, turn: Turn) -> Value {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    if !turn.tools.iter().any(|t| t.name == name) {
        return tool_result(&format!("No such tool: {name}"), true, None);
    }
    let Some(host) = turn.host else {
        return tool_result("No turn is running, so no tool can be run now.", true, None);
    };
    match host.tool(name, args).await {
        Some(r) => tool_result(&r.text, r.is_error, r.image.as_ref()),
        None => tool_result("The turn was stopped.", true, None),
    }
}

#[cfg(test)]
mod tests;
