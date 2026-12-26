//! The agent's own `/` commands: which it offers, and which AnyBot passes on (INV-acp-3).

use std::path::Path;
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};

use super::live::Live;
use super::prompt::{To, blocks, command_blocks};
use super::{Acp, handshake};
use crate::error::{ErrorKind, ProviderError};
use crate::types::Request;

/// How long a new session has to list its commands: it does so on its own, soon after the start.
const LIST_WAIT: Duration = Duration::from_secs(3);

/// One command the agent offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentCommand {
    /// What is typed after the `/`.
    pub name: String,
    /// What it does, in the agent's words.
    pub description: String,
    /// What to type after the name; may be empty.
    pub hint: String,
}

/// Commands that change what the agent may do, who is signed in or who can reach it (its plugins and MCP servers
/// run as the person, outside the gate), and those AnyBot has its own way for (the model, a new conversation).
const CLOSED: [&str; 26] = [
    "add-dir",
    "agents",
    "allowed-tools",
    "approvals",
    "clear",
    "config",
    "exit",
    "fast",
    "hooks",
    "login",
    "logout",
    "marketplace",
    "mcp",
    "mode",
    "model",
    "new",
    "permissions",
    "plugin",
    "plugins",
    "quit",
    "rc",
    "remote-control",
    "resume",
    "sandbox",
    "settings",
    "update-config",
];

/// The commands of an `available_commands_update` that are passed on; `None` for any other update.
pub(super) fn read(update: &Value) -> Option<Vec<AgentCommand>> {
    if update["sessionUpdate"] != "available_commands_update" {
        return None;
    }
    let text = |v: &Value| v.as_str().unwrap_or_default().trim().to_owned();
    let all = update["availableCommands"].as_array()?;
    let mut out: Vec<AgentCommand> = Vec::new();
    for c in all {
        let name = text(&c["name"]).trim_start_matches('/').to_owned();
        let known = out.iter().any(|o| o.name == name);
        if name.is_empty() || name.contains(char::is_whitespace) || closed(&name) || known {
            continue;
        }
        out.push(AgentCommand {
            name,
            description: text(&c["description"]),
            hint: text(&c["input"]["hint"]),
        });
    }
    Some(out)
}

fn closed(name: &str) -> bool {
    CLOSED.contains(&name.to_lowercase().as_str())
}

/// What `text` calls, if it starts with `/name`.
fn called(text: &str) -> Option<&str> {
    text.trim_start()
        .strip_prefix('/')?
        .split_whitespace()
        .next()
}

/// `text` when it is one of the commands `offered`.
pub(super) fn command<'a>(text: &'a str, offered: &[AgentCommand]) -> Option<&'a str> {
    let name = called(text).filter(|n| !closed(n))?;
    offered
        .iter()
        .any(|c| c.name == name)
        .then(|| text.trim_start())
}

/// `text` as words only: an agent runs whatever starts with `/`, listed or not.
pub(super) fn as_words(text: String) -> String {
    if text.trim_start().starts_with('/') {
        format!("{}\n{text}", crate::words::NOT_A_COMMAND)
    } else {
        text
    }
}

impl Acp {
    /// The agent's commands in `cwd`: as a session there last listed them, else from one started just to ask
    /// (no prompt is sent, so it costs nothing).
    pub async fn commands(&self, cwd: &Path) -> Vec<AgentCommand> {
        if let Some(known) = self.pool.commands(&self.spec.key, cwd) {
            return known;
        }
        let Ok(started) = handshake::start(&self.spec, cwd, self.wait).await else {
            return Vec::new();
        };
        let mut live = Live::new(started, cwd.to_path_buf());
        handshake::wait_commands(&mut live.peer, LIST_WAIT).await;
        live.peer.kill().await;
        self.keep_commands(&live);
        live.peer.commands.take().unwrap_or_default()
    }

    /// Remember what `live` listed, for the menu.
    pub(super) fn keep_commands(&self, live: &Live) {
        if let Some(list) = &live.peer.commands {
            self.pool.keep_commands(&self.spec.key, &live.cwd, list);
        }
    }

    /// What to send for `req`: one of the agent's own commands as it is, else the conversation, with the names of
    /// AnyBot's tools (`names`) when they changed.
    pub(super) async fn prompt_for(
        &self,
        live: &mut Live,
        names: &[String],
        req: &Request,
    ) -> Result<Vec<Value>, ProviderError> {
        if req.command.is_some() && live.peer.commands.is_none() {
            handshake::wait_commands(&mut live.peer, LIST_WAIT).await;
        }
        let offered = live.peer.commands.clone().unwrap_or_default();
        let to = To {
            primed: live.primed,
            images: live.caps.image,
            commands: &offered,
        };
        if let Some(prompt) = command_blocks(req, to) {
            return Ok(prompt);
        }
        let mut prompt = blocks(req, to).ok_or_else(|| ProviderError::new(ErrorKind::Other))?;
        if live.mcp.is_some() && !names.is_empty() && names != live.told {
            let text = crate::words::anybot_tools(&names.join(", "));
            match prompt.first_mut().filter(|b| b["type"] == "text") {
                Some(b) => {
                    let said = b["text"].as_str().unwrap_or_default();
                    b["text"] = json!(format!("{text}\n\n{said}"));
                }
                None => prompt.insert(0, json!({ "type": "text", "text": text })),
            }
            live.told = names.to_vec();
        }
        live.primed = true;
        Ok(prompt)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::json;

    use super::*;

    fn offered(names: &[&str]) -> Vec<AgentCommand> {
        let list: Vec<Value> = names
            .iter()
            .map(|n| json!({ "name": n, "description": " d ", "input": { "hint": "[x]" } }))
            .collect();
        let update =
            json!({ "sessionUpdate": "available_commands_update", "availableCommands": list });
        read(&update).unwrap()
    }

    #[test]
    fn the_offered_commands_are_read_and_those_that_open_the_agent_are_left_out() {
        let got = offered(&[
            "init",
            "plugin",
            "init",
            "a b",
            "",
            "mcp:docs:find",
            "Remote-Control",
        ]);
        let names: Vec<&str> = got.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["init", "mcp:docs:find"]);
        assert_eq!(
            (got[0].description.as_str(), got[0].hint.as_str()),
            ("d", "[x]")
        );
        assert_eq!(read(&json!({ "sessionUpdate": "plan" })), None);
        let bare = json!({ "sessionUpdate": "available_commands_update",
            "availableCommands": [{ "name": "compact", "description": "", "input": null }] });
        assert_eq!(read(&bare).unwrap()[0].hint, "");
    }

    proptest! {
        // INV-acp-3
        #[test]
        fn only_an_offered_command_goes_as_one(
            name in prop_oneof!["[a-z:-]{1,8}", proptest::sample::select(CLOSED.to_vec()).prop_map(str::to_owned)],
            space in "[ \n]{0,2}",
            rest in "( [^/]{0,9})?",
            has in proptest::collection::vec("[a-z:-]{1,8}", 0..3),
            listed in any::<bool>(),
        ) {
            let mut names: Vec<&str> = has.iter().map(String::as_str).collect();
            if listed {
                names.push(&name);
            }
            let offered = offered(&names);
            let text = format!("{space}/{name}{rest}");
            let goes = command(&text, &offered);
            prop_assert_eq!(goes.is_some(), names.contains(&name.as_str()) && !CLOSED.contains(&name.as_str()));
            prop_assert!(goes.is_none_or(|t| t.starts_with('/')));
            prop_assert!(!as_words(text).trim_start().starts_with('/'));
        }
    }
}
