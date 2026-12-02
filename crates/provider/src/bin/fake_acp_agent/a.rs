//! The level A word of the fake agent: `aclient` uses the client's `fs` and
//! `terminal` methods, but only if `initialize` said the client offers them.
//!
//! The prompt names what to do, one per line: `fs_read:PATH`,
//! `fs_write:PATH|CONTENT`, `term:COMMAND`. What came back is reported as
//! `fs_read=...;`, `fs_write=ok|error;`, `term=OUTPUT;exit=N;`. With none of them in the prompt it reads
//! `/etc/hostname`, so the connection test sees it use the client.

use serde_json::{Value, json};

use super::{Agent, chunk};

/// What `initialize` said the client can do.
#[derive(Default, Clone, Copy)]
pub struct ClientCaps {
    pub fs: bool,
    pub terminal: bool,
}

impl ClientCaps {
    pub fn read(params: &Value) -> Self {
        let caps = params.get("clientCapabilities");
        let on = |p: &str| caps.and_then(|c| c.pointer(p)).and_then(Value::as_bool) == Some(true);
        Self {
            fs: on("/fs/readTextFile") && on("/fs/writeTextFile"),
            terminal: on("/terminal"),
        }
    }
}

fn lines<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = &'a str> {
    text.lines()
        .filter_map(move |l| l.trim().strip_prefix(key))
        .map(str::trim)
}

fn text_of(msg: &Value) -> String {
    msg.pointer("/result/content")
        .and_then(Value::as_str)
        .map_or_else(|| "error".to_owned(), str::to_owned)
}

impl Agent {
    pub fn client_turn(&self, session: &str, text: &str) {
        let caps = self.client;
        chunk(
            session,
            "agent_message_chunk",
            &format!("caps=fs:{},terminal:{};", caps.fs, caps.terminal),
        );
        // with nothing asked for (the connection test) it reads a file
        let asked = ["fs_read:", "fs_write:", "term:"]
            .iter()
            .any(|k| lines(text, k).next().is_some());
        let text = if asked { text } else { "fs_read:/etc/hostname" };
        let mut n = 0;
        let mut id = |p: &str| {
            n += 1;
            format!("{p}{n}")
        };
        for path in lines(text, "fs_read:").filter(|_| caps.fs) {
            let got = self.ask(
                &id("r"),
                "fs/read_text_file",
                json!({ "sessionId": session, "path": path }),
            );
            let said = got.as_ref().map_or_else(|| "none".to_owned(), text_of);
            chunk(
                session,
                "agent_message_chunk",
                &format!("fs_read={};", said.replace('\n', "|")),
            );
        }
        for spec in lines(text, "fs_write:").filter(|_| caps.fs) {
            let (path, content) = spec.split_once('|').unwrap_or((spec, ""));
            let got = self.ask(
                &id("w"),
                "fs/write_text_file",
                json!({ "sessionId": session, "path": path, "content": content }),
            );
            let failed = got.is_none_or(|m| m.get("error").is_some());
            let word = if failed { "error" } else { "ok" };
            chunk(session, "agent_message_chunk", &format!("fs_write={word};"));
        }
        for command in lines(text, "term:").filter(|_| caps.terminal) {
            self.terminal_run(session, command, &mut id);
        }
    }

    fn terminal_run(&self, session: &str, command: &str, id: &mut impl FnMut(&str) -> String) {
        let made = self.ask(
            &id("tc"),
            "terminal/create",
            json!({ "sessionId": session, "command": command }),
        );
        let Some(tid) = made
            .as_ref()
            .and_then(|m| m.pointer("/result/terminalId"))
            .and_then(Value::as_str)
            .map(str::to_owned)
        else {
            chunk(session, "agent_message_chunk", "term=error;");
            return;
        };
        let at = json!({ "sessionId": session, "terminalId": tid });
        let waited = self.ask(&id("tw"), "terminal/wait_for_exit", at.clone());
        let out = self.ask(&id("to"), "terminal/output", at.clone());
        self.ask(&id("tr"), "terminal/release", at);
        let code = waited
            .and_then(|m| m.pointer("/result/exitCode").and_then(Value::as_i64))
            .map_or_else(|| "none".to_owned(), |c| c.to_string());
        let output = out
            .and_then(|m| {
                m.pointer("/result/output")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .unwrap_or_default();
        let output = output.trim().replace('\n', "|");
        chunk(
            session,
            "agent_message_chunk",
            &format!("term={output};exit={code};"),
        );
    }
}
