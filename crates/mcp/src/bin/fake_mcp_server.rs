//! A small MCP server for the tests: speaks JSON-RPC over stdio, or over streamable HTTP with `--http`
//! (prints `PORT=<n>` first). Tools: `echo` (read only), `add_note` (writes), `picture` (an image),
//! `fail` (an error result), `getenv` (the value of an environment variable of this process), `quit`
//! (ends the process) and `grow` (adds the tool `extra` and announces the change, stdio only).

use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

/// A 1x1 PNG.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

static GROWN: AtomicBool = AtomicBool::new(false);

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
        "initialize" => json!({
            "protocolVersion": params["protocolVersion"],
            "capabilities": {"tools": {"listChanged": true}},
            "serverInfo": {"name": "fake", "version": "0.1.0"},
        }),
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
    let mut r = BufReader::new(stream);
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).await? == 0 {
            return Ok(());
        }
        let method = line
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_owned();
        let mut length = 0usize;
        loop {
            let mut h = String::new();
            r.read_line(&mut h).await?;
            let h = h.trim_end();
            if h.is_empty() {
                break;
            }
            if let Some((name, value)) = h.split_once(':')
                && name.eq_ignore_ascii_case("content-length")
            {
                length = value.trim().parse().unwrap_or(0);
            }
        }
        let mut body = vec![0u8; length];
        r.read_exact(&mut body).await?;
        let (status, payload) = if method == "POST" {
            match serde_json::from_slice::<Value>(&body).map(|m| handle(&m).0) {
                Ok(Some(answer)) => ("200 OK", answer.to_string()),
                _ => ("202 Accepted", String::new()),
            }
        } else {
            ("405 Method Not Allowed", String::new())
        };
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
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
    if std::env::args().any(|a| a == "--http") {
        http()
    } else {
        stdio()
    }
}
