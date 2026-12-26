//! A Bot that changed code in a project is told the type errors before its
//! answer stands: the project's own checker runs once it says it is done, as a
//! `shell` call like the Bot's own (the same gate, sandbox, time limit and row
//! in the chat). Nothing runs that the gate would ask about.

use std::path::{Path, PathBuf};

use anybot_core::Run;
use anybot_provider::{Message, Role};
use anybot_store::Event;
use anybot_tools::GateCall;
use serde_json::{Value, json};

use crate::code_words as words;
use crate::error::Result;
use crate::project::TYPECHECK as CALL;
use crate::turn::exec::Ran;
use crate::turn::machine::Phase;
use crate::turn::{Call, Turn};

mod checkers;
mod found;

use checkers::Checker;

/// How many times in one turn the Bot is sent back to its errors.
const ROUNDS: usize = 3;
/// Seconds a check may take before it goes on in the background (then the Bot hears of its end like of any command's).
const WAIT_S: u64 = 120;

/// When the turn was last checked.
fn checked_at(runs: &[Run]) -> Option<u64> {
    let ours = |r: &&Run| r.call_id.as_deref().is_some_and(|i| i.starts_with(CALL));
    runs.iter().filter(ours).filter_map(|r| r.seq).max()
}

/// The files helpers brought back into the project after `last`, and when.
fn brought(events: &[Event], last: Option<u64>) -> Vec<(u64, PathBuf)> {
    let mut out = Vec::new();
    for e in events.iter().filter(|e| Some(e.seq) > last) {
        let body: Value = serde_json::from_str(&e.data.body).unwrap_or_default();
        let files = body["detail"]["brought"].as_array();
        let files = files.into_iter().flatten().filter_map(Value::as_str);
        out.extend(files.map(|f| (e.seq, PathBuf::from(f))));
    }
    out
}

/// The files of this computer the turn changed since it was last checked, and how often it was.
fn changed(runs: &[Run]) -> (Vec<&Run>, usize) {
    let ours = |r: &&Run| r.call_id.as_deref().is_some_and(|i| i.starts_with(CALL));
    let last = checked_at(runs);
    let rounds = runs.iter().filter(ours).count();
    let new = runs
        .iter()
        .filter(|r| r.name == "edit_file" && r.ok && r.seq > last && r.machine.is_none())
        .collect();
    (new, rounds)
}

/// Whether the Bot ran this checker itself after its last change, and it passed.
fn passed_already(runs: &[Run], c: &Checker, since: Option<u64>) -> bool {
    runs.iter().any(|r| {
        r.name == "shell"
            && r.ok
            && r.seq > since
            && r.command.as_deref().is_some_and(|line| c.is_in(line))
    })
}

impl Turn<'_> {
    /// The model says it is done: check the code it changed. `Some` when it has errors to go back to.
    pub(super) async fn check_types(&mut self) -> Result<Option<Phase>> {
        if self.project.is_empty() || self.cut.0 || *self.stop.borrow() {
            return Ok(None);
        }
        let db = self.agent.db();
        let events = db.turn_tool_events(self.thread.id, self.id).await?;
        let runs = super::runs::runs_of(&events);
        let (new, rounds) = changed(&runs);
        let since = new.iter().filter_map(|r| r.seq).max();
        let brought = brought(&events, checked_at(&runs));
        let since = since.max(brought.iter().map(|b| b.0).max());
        let project = anybot_tools::paths::project_dir(db, Some(self.thread.id)).await;
        let (Some(dir), Some(home)) = (project, std::env::home_dir()) else {
            return Ok(None);
        };
        if (new.is_empty() && brought.is_empty()) || rounds >= ROUNDS {
            return Ok(None);
        }
        let files: Vec<PathBuf> = new
            .iter()
            .filter_map(|r| r.path.as_deref())
            .map(|p| anybot_tools::paths::real_path(p, &home, &dir))
            .chain(brought.into_iter().map(|b| b.1))
            .collect();
        let mut said = Vec::new();
        for c in checkers::of(&dir, &files) {
            if passed_already(&runs, &c, since) {
                continue;
            }
            if let Some(text) = self.run_checker(&c, &files).await? {
                said.push(text);
            }
        }
        if said.is_empty() {
            return Ok(None);
        }
        let text = words::type_errors(&said.join("\n\n"));
        self.record_step().await?;
        self.emit("loop.hint", json!({ "text": text })).await?;
        self.messages.push(Message::text(Role::User, text));
        self.prompt_dirty = true;
        Ok(Some(Phase::Prepare))
    }

    /// Run one checker, if the gate lets it at once; its errors in words, if there are any.
    async fn run_checker(&self, c: &Checker, files: &[PathBuf]) -> Result<Option<String>> {
        let Some(shell) = self.tools.iter().find(|t| t.name() == "shell") else {
            return Ok(None);
        };
        let args = json!({ "command": c.line, "timeout": WAIT_S });
        let call = Call {
            id: format!("{CALL}{}-{}-{}", self.id, self.step, c.name),
            name: "shell".to_owned(),
            args_json: args.to_string(),
        };
        let ask = GateCall {
            bot_id: self.who,
            thread_id: self.thread.id,
            turn_id: self.id,
            step: self.step,
            call_id: call.id.clone(),
            tool: call.name.clone(),
            category: anybot_tools::gate_category(&**shell),
            args,
            stop: self.stop.clone(),
        };
        if !self.agent.toolbox().gate().would_allow(&ask).await {
            return Ok(None);
        }
        let Ran::Result(text, true, ..) = self.run_one(&call).await? else {
            return Ok(None);
        };
        let found = found::Found::read(&text, files);
        Ok(found.words(&c.line))
    }
}

/// `path` as it is written in a command run in `dir`; `None` when a shell would read it as something else.
fn shown(dir: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(dir).ok()?.to_str()?;
    let plain = |c: char| c.is_alphanumeric() || "/._-@+".contains(c);
    (!rel.starts_with('-') && rel.chars().all(plain)).then(|| rel.to_owned())
}

#[cfg(test)]
mod tests;
