//! A pretend ACP agent for tests; its behaviour is chosen by command line words.
//!
//! Words: `echo` (answer with pid, session, environment check and the prompt),
//! `metareport` (answer with the `_meta` of `session/new`),
//! `login` (session/new asks for sign-in), `tool` (run a tool without
//! asking), `permission` (ask permission and read a file, report the
//! answers), `slow` (never finish, ignore cancel), `slowcancel` (never finish,
//! honour cancel), `silent` (never write after the prompt), `crash` (exit on
//! prompt), `models` (offer two models and report the chosen one),
//! `config` (the same, offered as a `configOptions` model option), `plan`
//! (report the Claude Code allowance: five hours 0.32, seven days 18),
//! `usage` (answer `/usage` the Claude Code way: a `_claude/sdkMessage` with
//! the report, only if `session/new` asked for raw messages), `status`
//! (answer `/status` the Codex way: text lines), `usagetext` (answer with
//! words nobody can parse), `load` (advertise `loadSession` and replay a
//! little history on `session/load`), `resume` (advertise
//! `sessionCapabilities.resume`), `slowfirst` (the prompt `hi` behaves like
//! `slowcancel`; any other prompt is answered like `echo`), `aclient` (level A:
//! use the client's `fs` and `terminal` methods, see `fake_acp_agent/a.rs`), `images` (take pictures; `echo`
//! shows each as `<MIME N>`, N characters of base64), `commands` (list a few `/` commands after `session/new`,
//! see `fake_acp_agent/c.rs`).

#[path = "fake_acp_agent/a.rs"]
mod a;
#[path = "fake_acp_agent/b.rs"]
mod b;
#[path = "fake_acp_agent/c.rs"]
mod c;

use std::io::{BufRead, Write};
use std::sync::mpsc;
use std::time::Duration;

use serde_json::{Value, json};

fn send(v: &Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

fn chunk(session: &str, kind: &str, text: &str) {
    send(
        &json!({ "jsonrpc": "2.0", "method": "session/update", "params": {
            "sessionId": session,
            "update": { "sessionUpdate": kind, "content": { "type": "text", "text": text } },
        }}),
    );
}

/// A `usage_update` the way claude-agent-acp sends the plan allowance.
fn rate_limit(session: &str, kind: &str, utilization: f64, resets_at: i64) {
    send(
        &json!({ "jsonrpc": "2.0", "method": "session/update", "params": {
            "sessionId": session,
            "update": { "sessionUpdate": "usage_update", "used": 1, "size": 2,
                "_meta": { "_claude/rateLimit": {
                    "status": "allowed", "rateLimitType": kind,
                    "utilization": utilization, "resetsAt": resets_at } } },
        }}),
    );
}

fn reply(id: &Value, result: &Value) {
    send(&json!({ "jsonrpc": "2.0", "id": id, "result": result }));
}

fn key_vars_present() -> String {
    let names = [
        "ANTHROPIC_API_KEY",
        "OPENAI_API_KEY",
        "GEMINI_API_KEY",
        "GOOGLE_API_KEY",
        "XAI_API_KEY",
        "CURSOR_API_KEY",
        "OPENROUTER_API_KEY",
    ];
    // a test double: it only has to say which of the key variables reached it
    let found: Vec<String> = std::env::vars_os()
        .filter_map(|(k, _)| {
            let name = k.to_string_lossy().into_owned();
            names.contains(&name.as_str()).then_some(name)
        })
        .collect();
    found.join(",")
}

struct Agent {
    words: Vec<String>,
    lines: mpsc::Receiver<Value>,
    sessions: u32,
    model: String,
    /// `session/new` asked for raw SDK messages.
    raw: bool,
    /// The `_meta` that `session/new` carried (`null` when none).
    meta: Value,
    /// The MCP server `session/new` gave: port and bearer token.
    mcp: Option<(u16, String)>,
    /// With `mcpearly`: the tools the MCP server listed during `session/new`.
    early: Option<Vec<String>>,
    /// `authenticate` was called.
    authed: bool,
    /// The session mode, as `session/set_mode` left it.
    mode: String,
    /// What `initialize` said the client can do.
    client: a::ClientCaps,
}

impl Agent {
    fn has(&self, w: &str) -> bool {
        self.words.iter().any(|x| x == w)
    }

    fn next(&self, wait: Duration) -> Option<Value> {
        self.lines.recv_timeout(wait).ok()
    }

    fn capabilities(&self) -> Value {
        let mut caps = json!({});
        if self.has("load") {
            caps["loadSession"] = json!(true);
        }
        if self.has("resume") {
            caps["sessionCapabilities"] = json!({ "resume": {} });
        }
        if self.has("mcp") || self.has("permopts") || self.has("aclient") {
            caps["mcpCapabilities"] = json!({ "http": true, "sse": false });
        }
        if self.has("images") {
            caps["promptCapabilities"] = json!({ "image": true });
        }
        caps
    }

    fn new_session(&mut self, id: &Value, params: &Value) {
        let cwd = params.get("cwd").and_then(Value::as_str).unwrap_or("");
        if !std::path::Path::new(cwd).is_absolute() {
            let message =
                format!("Invalid params: `cwd` must be an absolute path, but received: {cwd}");
            send(&json!({ "jsonrpc": "2.0", "id": id,
                "error": { "code": -32602, "message": message } }));
            return;
        }
        if self.has("login") || ((self.has("oauth") || self.has("oauthfail")) && !self.authed) {
            send(&json!({ "jsonrpc": "2.0", "id": id,
                "error": { "code": -32000, "message": "Authentication required" } }));
            return;
        }
        self.sessions += 1;
        self.mcp = b::mcp_server(params);
        if self.has("mcpearly") {
            self.early = Some(self.mcp_list());
        }
        self.meta = params.get("_meta").cloned().unwrap_or(Value::Null);
        self.raw = params
            .pointer("/_meta/claudeCode/emitRawSDKMessages")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let mut result =
            json!({ "sessionId": format!("s{}-{}", std::process::id(), self.sessions) });
        if self.has("codexlike") {
            result["modes"] = b::modes();
        }
        if self.has("models") {
            result["models"] = json!({
                "currentModelId": "m-a",
                "availableModels": [
                    { "modelId": "m-a", "name": "A" },
                    { "modelId": "m-b", "name": "B" },
                ],
            });
        }
        if self.has("config") {
            result["configOptions"] = json!([
                { "id": "mode", "name": "Mode", "category": "mode", "type": "select",
                  "currentValue": "ask", "options": [{ "value": "ask", "name": "Ask" }] },
                { "id": "model", "name": "Model", "category": "model", "type": "select",
                  "currentValue": "m-a",
                  "options": [
                      { "value": "m-a", "name": "A" },
                      { "group": "more", "name": "More", "options": [{ "value": "m-b", "name": "B" }] },
                  ] },
            ]);
        }
        reply(id, &result);
        if self.has("commands") {
            c::list_commands(&result["sessionId"]);
        }
    }

    fn set_option(&mut self, id: &Value, params: &Value) {
        if params.get("configId").and_then(Value::as_str) != Some("model") {
            send(
                &json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32602, "message": "Unknown config option" } }),
            );
            return;
        }
        let value = params.get("value").cloned().unwrap_or(Value::Null);
        self.set_model(id, &json!({ "modelId": value }));
    }

    fn set_model(&mut self, id: &Value, params: &Value) {
        let model = params
            .get("modelId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if model == "m-bad" {
            send(
                &json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32602, "message": "no" } }),
            );
        } else {
            self.model = model.to_owned();
            reply(id, &json!({}));
        }
    }

    /// Wait for the answer to our own request `rid`, returning its result.
    fn ask(&self, rid: &str, method: &str, params: &Value) -> Option<Value> {
        send(&json!({ "jsonrpc": "2.0", "id": rid, "method": method, "params": params }));
        loop {
            let msg = self.next(Duration::from_secs(5))?;
            if msg.get("id").and_then(Value::as_str) == Some(rid) {
                return Some(msg);
            }
        }
    }

    fn act_without_asking(&self, id: &Value, session: &str) {
        chunk(
            session,
            "agent_message_chunk",
            &format!("pid={};", std::process::id()),
        );
        send(
            &json!({ "jsonrpc": "2.0", "method": "session/update", "params": {
                "sessionId": session,
                "update": { "sessionUpdate": "tool_call", "toolCallId": "t1",
                            "title": "rm -rf", "kind": "execute", "status": "in_progress" },
            }}),
        );
        self.wait_cancel(id);
    }

    fn ask_things(&self, session: &str) {
        let perm = self.ask(
            "p1",
            "session/request_permission",
            &json!({ "sessionId": session }),
        );
        let outcome = perm
            .and_then(|m| {
                m.pointer("/result/outcome/outcome")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .unwrap_or_default();
        chunk(session, "agent_message_chunk", &format!("perm={outcome};"));
        let fs = self.ask(
            "f1",
            "fs/read_text_file",
            &json!({ "sessionId": session, "path": "/etc/hostname" }),
        );
        let failed = fs.is_some_and(|m| m.get("error").is_some());
        chunk(
            session,
            "agent_message_chunk",
            &format!("fs_error={failed}"),
        );
    }

    /// Answer the usage command of the Claude Code or Codex kind.
    fn report_usage(&self, session: &str) {
        if self.has("status") {
            chunk(
                session,
                "agent_message_chunk",
                "Rate limits\n**5h limit:** 68% left (resets 14:30)\n**weekly:** 90% left (resets 09:00 on 8 Dec)\n",
            );
        } else if self.has("usagetext") {
            chunk(
                session,
                "agent_message_chunk",
                "Usage: plenty left, trust me",
            );
        } else {
            let limit = |kind: &str, percent: u32, scope: Value| {
                json!({ "kind": kind, "percent": percent, "scope": scope,
                        "resets_at": "2030-01-01T00:00:00Z",
                        "severity": if percent >= 40 { "warning" } else { "normal" } })
            };
            if self.raw {
                send(
                    &json!({ "jsonrpc": "2.0", "method": "_claude/sdkMessage", "params": {
                        "sessionId": session,
                        "message": { "type": "system", "usage_report": { "rate_limits": { "limits": [
                            limit("session", 32, Value::Null),
                            limit("weekly_all", 18, Value::Null),
                            limit("weekly_scoped", 40, json!({ "model": { "display_name": "Opus" } })),
                        limit("weekly_scoped", 5, json!({ "model": { "display_name": "Sonnet" } })),
                        ] } } },
                    }}),
                );
            }
            chunk(session, "agent_message_chunk", "usage shown");
        }
    }

    /// Answer with what the agent knows about itself and the prompt.
    fn echo(&self, session: &str, text: &str) {
        if self.has("metareport") {
            chunk(
                session,
                "agent_message_chunk",
                &format!("meta={}", self.meta),
            );
            return;
        }
        chunk(
            session,
            "agent_message_chunk",
            &format!("pid={};", std::process::id()),
        );
        chunk(
            session,
            "agent_message_chunk",
            &format!("session={session};"),
        );
        chunk(
            session,
            "agent_message_chunk",
            &format!("env=[{}];", key_vars_present()),
        );
        chunk(session, "agent_message_chunk", &format!("prompt={text}"));
    }

    fn prompt(&self, id: &Value, params: &Value) {
        let session = params
            .get("sessionId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let text = c::prompt_text(params);
        let text = text.as_str();
        if self.has("crash") {
            eprintln!("boom: crashed on purpose");
            std::process::exit(1);
        }
        if self.has("silent") {
            std::thread::sleep(Duration::from_secs(30));
            return;
        }
        chunk(session, "agent_thought_chunk", "想一想");
        if self.has("usage") || self.has("status") || self.has("usagetext") {
            self.report_usage(session);
        } else if self.has("plan") {
            let soon = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
            rate_limit(session, "five_hour", 0.32, soon + 2 * 3600);
            rate_limit(session, "seven_day", 18.0, soon + 3 * 86_400);
            chunk(session, "agent_message_chunk", "ok");
        } else if self.has("slowfirst") && text == "hi" {
            chunk(
                session,
                "agent_message_chunk",
                &format!("pid={};", std::process::id()),
            );
            self.wait_cancel(id);
            return;
        } else if self.has("cwd") {
            let here = std::env::current_dir().unwrap_or_default();
            chunk(
                session,
                "agent_message_chunk",
                &format!("cwd={};pid={};", here.display(), std::process::id()),
            );
        } else if self.has("metareport") || self.has("echo") || self.has("slowfirst") {
            self.echo(session, text);
        } else if self.has("models") || self.has("config") {
            chunk(
                session,
                "agent_message_chunk",
                &format!("model={}", self.model),
            );
        } else if self.has("tool") {
            self.act_without_asking(id, session);
            return;
        } else if self.has("aclient") {
            self.client_turn(session, text);
        } else if self.level_b_turn(session, text) {
        } else if self.has("permission") {
            self.ask_things(session);
        } else if self.has("slow") || self.has("slowcancel") {
            chunk(
                session,
                "agent_message_chunk",
                &format!("pid={};", std::process::id()),
            );
            self.wait_cancel(id);
            return;
        } else {
            for part in ["one", " two", " three"] {
                chunk(session, "agent_message_chunk", part);
            }
        }
        reply(id, &json!({ "stopReason": "end_turn" }));
    }

    /// Hold the turn open; answer `cancelled` on `session/cancel` only if
    /// the words say we honour it.
    fn wait_cancel(&self, id: &Value) {
        let honour = self.has("slowcancel") || self.has("slowfirst") || self.has("tool");
        for _ in 0..300 {
            let Some(msg) = self.next(Duration::from_millis(100)) else {
                continue;
            };
            if msg.get("method").and_then(Value::as_str) == Some("session/cancel") && honour {
                reply(id, &json!({ "stopReason": "cancelled" }));
                return;
            }
        }
    }

    fn handle(&mut self, msg: &Value) {
        let id = msg.get("id").cloned().unwrap_or(Value::Null);
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        match msg.get("method").and_then(Value::as_str) {
            Some("initialize") => {
                self.client = a::ClientCaps::read(&params);
                reply(
                    &id,
                    &json!({
                        "protocolVersion": 1,
                        "agentCapabilities": self.capabilities(),
                        "agentInfo": { "name": "fake-acp", "title": "Fake Agent", "version": "1.0" },
                        "authMethods": self.auth_methods(),
                    }),
                );
            }
            Some("session/new") => self.new_session(&id, &params),
            Some("authenticate") => self.authenticate(&id),
            Some("session/set_mode") => {
                self.mode = params["modeId"].as_str().unwrap_or_default().to_owned();
                reply(&id, &json!({}));
            }
            Some("session/load") if self.has("load") => {
                let session = params.get("sessionId").and_then(Value::as_str);
                chunk(
                    session.unwrap_or_default(),
                    "agent_message_chunk",
                    "舊的內容",
                );
                reply(&id, &Value::Null);
            }
            Some("session/resume") if self.has("resume") => {
                reply(&id, &json!({}));
            }
            Some("session/set_model") if !self.has("config") => self.set_model(&id, &params),
            Some("session/set_config_option") => self.set_option(&id, &params),
            Some("session/prompt") => self.prompt(&id, &params),
            _ => {}
        }
    }
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let (tx, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str::<Value>(&line)
                && tx.send(v).is_err()
            {
                return;
            }
        }
    });
    let mut agent = Agent {
        words,
        lines,
        sessions: 0,
        model: "m-a".into(),
        raw: false,
        meta: Value::Null,
        mcp: None,
        early: None,
        authed: false,
        mode: "agent".into(),
        client: a::ClientCaps::default(),
    };
    while let Ok(msg) = agent.lines.recv() {
        agent.handle(&msg);
    }
}
