//! A Bot that changed code in a project is told the type errors before its
//! answer stands: the project's own checker runs once it says it is done, as a
//! `shell` call like the Bot's own (the same gate, sandbox, time limit and row
//! in the chat). Nothing runs that the gate would ask about.

use std::path::{Path, PathBuf};

use anybot_core::Run;
use anybot_tools::GateCall;
use serde_json::json;

use crate::code_words as words;
use crate::error::Result;
use crate::project::TYPECHECK as CALL;
use crate::turn::exec::Ran;
use crate::turn::machine::Phase;
use crate::turn::{Call, Turn};

mod checkers;
mod found;

use super::work::Work;
use checkers::Checker;

/// How many times in one turn the Bot is sent back to its errors.
const ROUNDS: usize = 3;
/// Seconds a check may take before it goes on in the background (then the Bot hears of its end like of any command's).
const WAIT_S: u64 = 120;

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
    pub(super) async fn check_types(&mut self, work: &Work) -> Result<Option<Phase>> {
        let new = work.since(CALL);
        if new.files.is_empty() || new.rounds >= ROUNDS {
            return Ok(None);
        }
        let files = &new.files;
        let mut said = Vec::new();
        for c in checkers::of(&work.dir, files) {
            if passed_already(&work.runs, &c, new.last) {
                continue;
            }
            if let Some(text) = self.run_checker(&c, files).await? {
                said.push(text);
            }
        }
        if said.is_empty() {
            return Ok(None);
        }
        let text = words::type_errors(&said.join("\n\n"));
        self.go_back(text).await.map(Some)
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
