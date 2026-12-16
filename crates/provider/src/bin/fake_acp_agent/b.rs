//! The level B words of the fake agent: use AnyBot's MCP server, ask
//! permission with real options, act without asking, sign in with
//! `authenticate`.
//!
//! * `mcp`: list the MCP tools, then call `NAME JSON` found after `call:` in
//!   the prompt, `repeat:N` times (default 1); report what came back.
//! * `mcpearly` (with `mcp`): list the tools once during `session/new`, as
//!   real agents do, and report that list in every turn. Every `mcp` turn
//!   also says whether the prompt told it of AnyBot's tools, and its pid.
//! * `permopts`: ask permission for `KIND|ARG` found after `perm:` in the
//!   prompt (`execute|ls -la`, `read|/etc/hosts`), report the option picked.
//! * `edittool`: like `permopts` for `KIND|PATH|NEW TEXT` after `edit:`: when
//!   allowed, change the file for real (kind `edit`), report the call with
//!   `status:` (`completed` by default) and a `diff` content, then (with
//!   `readback`) read the file back by itself.
//! * `autotool`: run a tool by itself (a `tool_call_update` that is already
//!   `in_progress`), then answer.
//! * `codexlike`: lists Codex's modes, and when asked runs `df -h` by itself
//!   without asking, reporting only with `tool_call` updates, then the mode.
//! * `oauth`: `session/new` fails until `authenticate` is called;
//!   `oauthfail`: and `authenticate` fails too.

use std::io::{Read, Write};
use std::net::TcpStream;

use serde_json::{Value, json};

use super::{Agent, chunk, reply, send};

/// Port and bearer token of the MCP server named in `session/new`.
pub fn mcp_server(params: &Value) -> Option<(u16, String)> {
    let server = params.pointer("/mcpServers/0")?;
    let url = server.get("url")?.as_str()?;
    let port = url.rsplit(':').next()?.split('/').next()?.parse().ok()?;
    let auth = server.pointer("/headers/0/value")?.as_str()?;
    Some((port, auth.strip_prefix("Bearer ")?.to_owned()))
}

/// The text after `key` up to the end of its line.
fn after<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let rest = text.split_once(key)?.1;
    Some(rest.lines().next().unwrap_or_default().trim())
}

fn post(port: u16, token: &str, body: &Value) -> Option<Value> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).ok()?;
    let body = body.to_string();
    let head = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).ok()?;
    stream.write_all(body.as_bytes()).ok()?;
    let mut all = String::new();
    stream.read_to_string(&mut all).ok()?;
    serde_json::from_str(all.split_once("\r\n\r\n")?.1).ok()
}

/// The modes Codex lists in `session/new`.
pub fn modes() -> Value {
    json!({ "currentModeId": "agent", "availableModes": [
        { "id": "read-only", "name": "Read-only" },
        { "id": "workspace-write", "name": "Workspace access" },
        { "id": "agent", "name": "Auto review" },
        { "id": "agent-full-access", "name": "Full access" },
    ] })
}

impl Agent {
    /// Run the turn of a level B word; false if none of them is in the words.
    pub fn level_b_turn(&self, session: &str, text: &str) -> bool {
        if self.has("mcp") {
            self.mcp_turn(session, text);
        } else if self.has("permopts") {
            self.permission_turn(session, text);
        } else if self.has("edittool") {
            self.edit_turn(session, text);
        } else if self.has("autotool") {
            self.auto_tool(session);
        } else if self.has("codexlike") {
            self.codex_like(session);
        } else {
            return false;
        }
        true
    }

    pub fn auth_methods(&self) -> Value {
        if self.has("oauth") || self.has("oauthfail") {
            json!([{ "id": "oauth-personal", "name": "Log in with Google" },
                   { "id": "gemini-api-key", "name": "Use Gemini API key" }])
        } else {
            json!([])
        }
    }

    pub fn authenticate(&mut self, id: &Value) {
        if self.has("oauthfail") {
            send(&json!({ "jsonrpc": "2.0", "id": id,
                "error": { "code": -32000, "message": "Authentication failed" } }));
        } else {
            self.authed = true;
            reply(id, &json!({}));
        }
    }

    /// Initialize the MCP server named in `session/new` and list its tools.
    pub fn mcp_list(&self) -> Vec<String> {
        let Some((port, token)) = self.mcp.clone() else {
            return Vec::new();
        };
        let rpc = |id: u32, method: &str, params: Value| {
            let body = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
            post(port, &token, &body).unwrap_or(Value::Null)
        };
        rpc(
            1,
            "initialize",
            json!({ "protocolVersion": "2025-03-26", "capabilities": {},
            "clientInfo": { "name": "fake", "version": "1" } }),
        );
        rpc(2, "tools/list", json!({}))
            .pointer("/result/tools")
            .and_then(Value::as_array)
            .map(|t| {
                t.iter()
                    .filter_map(|x| x["name"].as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn mcp_turn(&self, session: &str, text: &str) {
        let Some((port, token)) = self.mcp.clone() else {
            chunk(session, "agent_message_chunk", "mcp=none;");
            return;
        };
        let rpc = |id: u32, method: &str, params: Value| {
            let body = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
            post(port, &token, &body).unwrap_or(Value::Null)
        };
        let names = self.early.clone().unwrap_or_else(|| self.mcp_list());
        let told = if text.contains("[AnyBot") {
            "yes"
        } else {
            "no"
        };
        chunk(
            session,
            "agent_message_chunk",
            &format!(
                "mcp_list={};told={told};pid={};",
                names.join(","),
                std::process::id()
            ),
        );
        let Some(call) = after(text, "call:") else {
            return;
        };
        let (name, args) = call.split_once(' ').unwrap_or((call, "{}"));
        let args: Value = serde_json::from_str(args).unwrap_or_else(|_| json!({}));
        let times: u32 = after(text, "repeat:")
            .and_then(|n| n.parse().ok())
            .unwrap_or(1);
        for i in 0..times {
            let got = rpc(
                3 + i,
                "tools/call",
                json!({ "name": name, "arguments": args }),
            );
            let said = got
                .pointer("/result/content/0/text")
                .and_then(Value::as_str);
            let bad = got.pointer("/result/isError").and_then(Value::as_bool);
            chunk(
                session,
                "agent_message_chunk",
                &format!(
                    "mcp_result={};error={};",
                    said.unwrap_or("?").replace('\n', " "),
                    bad.unwrap_or(true)
                ),
            );
        }
    }

    pub fn permission_turn(&self, session: &str, text: &str) {
        let spec = after(text, "perm:").unwrap_or("execute|echo hi");
        let (kind, arg) = spec.split_once('|').unwrap_or((spec, ""));
        let raw = if kind == "execute" {
            json!({ "command": arg })
        } else {
            json!({ "file_path": arg })
        };
        send(
            &json!({ "jsonrpc": "2.0", "method": "session/update", "params": {
            "sessionId": session,
            "update": { "sessionUpdate": "tool_call", "toolCallId": "pc1", "title": spec,
                        "kind": kind, "status": "pending", "rawInput": raw } } }),
        );
        let got = self.ask(
            "pq1",
            "session/request_permission",
            &json!({
            "sessionId": session,
            "toolCall": { "toolCallId": "pc1", "title": spec, "kind": kind, "rawInput": raw },
            "options": [
                { "optionId": "always", "name": "Always allow", "kind": "allow_always" },
                { "optionId": "once", "name": "Allow", "kind": "allow_once" },
                { "optionId": "no", "name": "Reject", "kind": "reject_once" },
                { "optionId": "never", "name": "Always reject", "kind": "reject_always" },
            ] }),
        );
        let outcome = got.as_ref().and_then(|m| m.pointer("/result/outcome"));
        let picked = outcome
            .and_then(|o| o["optionId"].as_str().or(o["outcome"].as_str()))
            .unwrap_or("none");
        if picked == "once" || picked == "always" {
            send(
                &json!({ "jsonrpc": "2.0", "method": "session/update", "params": {
                "sessionId": session,
                "update": { "sessionUpdate": "tool_call_update", "toolCallId": "pc1",
                            "status": "in_progress" } } }),
            );
        }
        chunk(session, "agent_message_chunk", &format!("picked={picked};"));
    }

    /// Like Codex in its default mode: runs a command by itself, without
    /// asking, and only reports it with `tool_call` updates.
    pub fn codex_like(&self, session: &str) {
        let update = |u: Value| {
            send(&json!({ "jsonrpc": "2.0", "method": "session/update",
                "params": { "sessionId": session, "update": u } }));
        };
        update(
            json!({ "sessionUpdate": "tool_call", "toolCallId": "x1", "title": "df -h",
            "kind": "execute", "status": "in_progress", "rawInput": { "command": ["df", "-h"] } }),
        );
        update(
            json!({ "sessionUpdate": "tool_call_update", "toolCallId": "x1",
            "status": "completed" }),
        );
        chunk(
            session,
            "agent_message_chunk",
            &format!("mode={};disk ok;", self.mode),
        );
    }

    pub fn auto_tool(&self, session: &str) {
        send(
            &json!({ "jsonrpc": "2.0", "method": "session/update", "params": {
            "sessionId": session,
            "update": { "sessionUpdate": "tool_call_update", "toolCallId": "r1", "title": "Read notes",
                        "kind": "read", "status": "in_progress",
                        "locations": [{ "path": "/tmp/notes.txt" }] } } }),
        );
        chunk(session, "agent_message_chunk", "auto done;");
    }

    pub fn edit_turn(&self, session: &str, text: &str) {
        let spec = after(text, "edit:").unwrap_or("edit|/tmp/x|hi");
        let mut parts = spec.splitn(3, '|');
        let (kind, path, new) = (
            parts.next().unwrap_or("edit"),
            parts.next().unwrap_or_default(),
            parts.next().unwrap_or_default().replace("\\n", "\n"),
        );
        let status = after(text, "status:").unwrap_or("completed");
        let old = std::fs::read_to_string(path).ok();
        let call = json!({ "toolCallId": "ed1", "title": spec, "kind": kind,
            "locations": [{ "path": path }], "rawInput": { "file_path": path } });
        let update = |u: Value| {
            send(&json!({ "jsonrpc": "2.0", "method": "session/update",
                "params": { "sessionId": session, "update": u } }));
        };
        let got = self.ask(
            "eq1",
            "session/request_permission",
            &json!({ "sessionId": session, "toolCall": call, "options": [
                { "optionId": "once", "name": "Allow", "kind": "allow_once" },
                { "optionId": "no", "name": "Reject", "kind": "reject_once" } ] }),
        );
        let picked = got
            .as_ref()
            .and_then(|m| m.pointer("/result/outcome/optionId"))
            .and_then(Value::as_str)
            .unwrap_or("none");
        if picked == "once" {
            update(
                json!({ "sessionUpdate": "tool_call_update", "toolCallId": "ed1",
                "status": "in_progress" }),
            );
            let content = if kind == "edit" {
                if status == "completed" {
                    if let Some(dir) = std::path::Path::new(path).parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    let _ = std::fs::write(path, &new);
                }
                json!([{ "type": "diff", "path": path, "oldText": old, "newText": new }])
            } else {
                json!([])
            };
            update(
                json!({ "sessionUpdate": "tool_call_update", "toolCallId": "ed1",
                "status": status, "content": content }),
            );
            if self.has("readback") || text.contains("readback") {
                for st in ["in_progress", "completed"] {
                    update(
                        json!({ "sessionUpdate": "tool_call_update", "toolCallId": "rd1",
                        "title": "Read", "kind": "read", "status": st,
                        "locations": [{ "path": path }] }),
                    );
                }
            }
        }
        chunk(session, "agent_message_chunk", &format!("picked={picked};"));
    }
}
