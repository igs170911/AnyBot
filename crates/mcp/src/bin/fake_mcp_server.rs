//! A small MCP server for the tests: speaks JSON-RPC over stdio, or over streamable HTTP with `--http`
//! (prints `PORT=<n>` first), where `--oauth` asks for a sign-in (`fake_mcp_server/oauth.rs`). Tools: `echo` (read only), `add_note` (writes), `picture` (an image),
//! `fail` (an error result), `getenv` (the value of an environment variable of this process), `quit`
//! (ends the process) and `grow` (adds the tool `extra` and announces the change, stdio only).
//! MCP Apps: `show_counter` has the screen `ui://counter/app.html` (`fake_mcp_app.html`), `bump` (changes the
//! count) and `peek` (only reads) are for that screen only, `tally` is for the model only, and `client_caps` says what the client advertised
//! in `initialize`.

#[path = "fake_mcp_server/oauth.rs"]
mod oauth;

use std::io::{self, BufRead, Write};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

/// A 1x1 PNG.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

/// The screen of `show_counter`.
const APP: &str = include_str!("fake_mcp_app.html");
const APP_URI: &str = "ui://counter/app.html";

static GROWN: AtomicBool = AtomicBool::new(false);
static COUNT: AtomicI64 = AtomicI64::new(0);
/// The capabilities the client sent in `initialize`.
static CAPS: Mutex<Option<Value>> = Mutex::new(None);

/// A tool with `_meta.ui`.
fn app_tool(name: &str, about: &str, read_only: bool, visibility: &[&str]) -> Value {
    let mut t = tool(name, about, read_only);
    t["inputSchema"] = json!({"type": "object", "properties": {"start": {"type": "integer"}}});
    t["_meta"] = json!({"ui": {"resourceUri": APP_URI, "visibility": visibility}});
    t
}

fn counted(text: &str) -> Value {
    let n = COUNT.load(Ordering::SeqCst);
    json!({"content": [{"type": "text", "text": format!("{text} {n}")}], "structuredContent": {"count": n}})
}

fn read(params: &Value) -> Option<Value> {
    (params["uri"] == APP_URI).then(|| {
        json!({"contents": [{"uri": APP_URI, "mimeType": "text/html;profile=mcp-app", "text": APP,
            "_meta": {"ui": {"prefersBorder": true}}}]})
    })
}

fn tool(name: &str, about: &str, read_only: bool) -> Value {
    json!({
        "name": name,
        "description": about,
        "inputSchema": {"type": "object", "properties": {"text": {"type": "string"}}},
        "annotations": {"readOnlyHint": read_only},
    })
}

fn tools() -> Vec<Value> {
    let mut all = vec![
        tool("echo", "Say the text back", true),
        tool("add_note", "Keep a note", false),
        tool("picture", "Return a picture", true),
        tool("fail", "Always fails", true),
        tool("grow", "Adds another tool", false),
        tool("getenv", "Value of a variable of this process", true),
        tool("quit", "Ends this process", false),
        tool("client_caps", "What the client advertised", true),
        app_tool("show_counter", "Show a counter", true, &["model", "app"]),
        app_tool("bump", "Add one to the counter", false, &["app"]),
        app_tool("peek", "Read the counter", true, &["app"]),
        app_tool("tally", "The counter, for the model only", true, &["model"]),
    ];
    if GROWN.load(Ordering::SeqCst) {
        all.push(tool("extra", "Added by grow", true));
    }
    all
}

fn text(t: &str, is_error: bool) -> Value {
    json!({"content": [{"type": "text", "text": t}], "isError": is_error})
}

fn call(params: &Value) -> Value {
    let args = &params["arguments"];
    let said = args["text"].as_str().unwrap_or_default();
    match params["name"].as_str().unwrap_or_default() {
        "echo" => text(&format!("echo: {said}"), false),
        "add_note" => text(&format!("noted: {said}"), false),
        "picture" => json!({"content": [{"type": "image", "data": PNG, "mimeType": "image/png"}]}),
        "fail" => text("it failed on purpose", true),
        "grow" => {
            GROWN.store(true, Ordering::SeqCst);
            text("grown", false)
        }
        "getenv" => {
            let found = std::env::vars_os().find(|(k, _)| k.to_str() == Some(said));
            let value = found.map(|(_, v)| v.to_string_lossy().into_owned());
            text(&value.unwrap_or_else(|| "unset".to_owned()), false)
        }
        "quit" => std::process::exit(0),
        "extra" => text("extra works", false),
        "client_caps" => {
            let caps = CAPS.lock().map(|c| c.clone()).unwrap_or_default();
            text(&caps.unwrap_or_default().to_string(), false)
        }
        "show_counter" => {
            COUNT.store(args["start"].as_i64().unwrap_or(1), Ordering::SeqCst);
            counted("count is")
        }
        "bump" => {
            COUNT.fetch_add(1, Ordering::SeqCst);
            counted("bumped to")
        }
        "peek" | "tally" => counted("count is"),
        other => text(&format!("no such tool {other}"), true),
    }
}

/// The answer to one message (none for a notification) and the notifications to send after it.
fn handle(msg: &Value) -> (Option<Value>, Vec<Value>) {
    let Some(id) = msg.get("id").filter(|i| !i.is_null()) else {
        return (None, Vec::new());
    };
    let params = &msg["params"];
    let mut after = Vec::new();
    let result = match msg["method"].as_str().unwrap_or_default() {
        "initialize" => {
            if let Ok(mut c) = CAPS.lock() {
                *c = Some(params["capabilities"].clone());
            }
            json!({
            "protocolVersion": params["protocolVersion"],
            "capabilities": {"tools": {"listChanged": true}, "resources": {}},
            "serverInfo": {"name": "fake", "version": "0.1.0"},
            })
        }
        "resources/read" => match read(params) {
            Some(r) => r,
            None => {
                let err = json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32002, "message": "resource not found"}});
                return (Some(err), after);
            }
        },
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => {
            if params["name"] == "grow" {
                after.push(json!({"jsonrpc": "2.0", "method": "notifications/tools/list_changed"}));
            }
            call(params)
        }
        "ping" => json!({}),
        _ => {
            let err = json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "method not found"}});
            return (Some(err), after);
        }
    };
    (
        Some(json!({"jsonrpc": "2.0", "id": id, "result": result})),
        after,
    )
}

fn stdio() -> io::Result<()> {
    let mut out = io::stdout();
    for line in io::stdin().lock().lines() {
        let Ok(msg) = serde_json::from_str::<Value>(&line?) else {
            continue;
        };
        let (answer, after) = handle(&msg);
        for m in answer.into_iter().chain(after) {
            writeln!(out, "{m}")?;
        }
        out.flush()?;
    }
    Ok(())
}

async fn serve(stream: TcpStream) -> io::Result<()> {
    let base = format!("http://{}", stream.local_addr()?);
    let mut r = BufReader::new(stream);
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).await? == 0 {
            return Ok(());
        }
        let mut words = line.split_whitespace().map(str::to_owned);
        let method = words.next().unwrap_or_default();
        let target = words.next().unwrap_or_default();
        let (mut length, mut token) = (0usize, String::new());
        loop {
            let mut h = String::new();
            r.read_line(&mut h).await?;
            let h = h.trim_end();
            if h.is_empty() {
                break;
            }
            let (name, value) = h.split_once(':').unwrap_or_default();
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().unwrap_or(0);
            } else if name.eq_ignore_ascii_case("authorization") {
                value.trim().clone_into(&mut token);
            }
        }
        let mut body = vec![0u8; length];
        r.read_exact(&mut body).await?;
        let said = String::from_utf8_lossy(&body);
        let (status, more, payload) = if let Some(a) = oauth::answer(&base, &target, &said) {
            a
        } else if let Some(how) = oauth::refused(&base, &token) {
            ("401 Unauthorized", how, String::new())
        } else if method == "POST" {
            match serde_json::from_slice::<Value>(&body).map(|m| handle(&m).0) {
                Ok(Some(answer)) => ("200 OK", String::new(), answer.to_string()),
                _ => ("202 Accepted", String::new(), String::new()),
            }
        } else {
            ("405 Method Not Allowed", String::new(), String::new())
        };
        let head = format!(
            "HTTP/1.1 {status}\r\n{more}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n",
            payload.len()
        );
        let out = r.get_mut();
        out.write_all(head.as_bytes()).await?;
        out.write_all(payload.as_bytes()).await?;
        out.flush().await?;
    }
}

fn http() -> io::Result<()> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    rt.block_on(async {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        println!("PORT={}", listener.local_addr()?.port());
        io::stdout().flush()?;
        loop {
            let (stream, _) = listener.accept().await?;
            tokio::spawn(serve(stream));
        }
    })
}

fn main() -> io::Result<()> {
    if let Some(a) = std::env::args().find(|a| a.starts_with("--oauth")) {
        let lives = a.split_once('=').and_then(|(_, n)| n.parse().ok());
        oauth::turn_on(lives.unwrap_or(3600));
    }
    if std::env::args().any(|a| a == "--http") {
        http()
    } else {
        stdio()
    }
}
