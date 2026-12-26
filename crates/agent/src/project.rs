//! The project a conversation works in (「寫程式」): the part of the prompt that
//! says where it is, and the project's own AGENTS.md and CLAUDE.md.

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use anybot_store::Thread;
use anybot_tools::GateCall;
use serde_json::json;
use tokio::sync::watch;

use crate::agent::Agent;
use crate::code_words as words;

/// How the id of a call begins that checks a project's types after the Bot changed it (`turn/reply/types.rs`):
/// the model never asked for it, so the model's own history has none of it (`prompt/steps.rs`).
pub(crate) const TYPECHECK: &str = "typecheck-";
/// The same of a run of the command the person set for the project (`turn/reply/work.rs`).
pub(crate) const AFTERCHECK: &str = "aftercheck-";

/// Whether the call `id` was made by the engine at the end of the Bot's work, not by the model.
pub(crate) fn made_by_engine(id: &str) -> bool {
    [TYPECHECK, AFTERCHECK].iter().any(|p| id.starts_with(p))
}

/// The files a project tells coding agents about itself in, at its root.
const DOCS: [&str; 2] = ["AGENTS.md", "CLAUDE.md"];
/// How much of them goes into the prompt, in characters.
const MAX_CHARS: usize = 40_000;
/// Files read at most, those named with `@path` included.
const MAX_FILES: usize = 12;

/// The prompt section for `thread`; empty when it works in no project. Read
/// again when each turn starts, so an edited file counts from the next message.
pub(crate) async fn section(agent: &Agent, thread: &Thread, who: i64) -> String {
    let Some(dir) = anybot_tools::paths::project_dir(agent.db(), Some(thread.id)).await else {
        return String::new();
    };
    let docs = docs(agent, thread, who, &dir).await;
    let copy = anybot_tools::paths::copied_from(&dir).map_or_else(String::new, |main| {
        words::own_copy(&main.display().to_string())
    });
    words::project_section(&dir.display().to_string(), &copy, &docs)
}

async fn docs(agent: &Agent, thread: &Thread, who: i64, dir: &Path) -> String {
    let mut wait: Vec<PathBuf> = DOCS.iter().rev().map(|d| dir.join(d)).collect();
    let mut seen: Vec<PathBuf> = Vec::new();
    let (mut out, mut left) = (String::new(), MAX_CHARS);
    while let Some(path) = wait.pop() {
        // a link is followed first: nothing outside the project comes in this way
        let Ok(path) = tokio::fs::canonicalize(&path).await else {
            continue;
        };
        if left == 0 || seen.len() == MAX_FILES || seen.contains(&path) || !path.starts_with(dir) {
            continue;
        }
        seen.push(path.clone());
        if blocked(agent, thread, who, &path).await {
            continue;
        }
        let Ok(bytes) = tokio::fs::read(&path).await else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        let (text, named) = without_imports(&text);
        let base = path.parent().unwrap_or(dir);
        wait.extend(named.iter().rev().map(|n| base.join(n)));
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let name = anybot_tools::paths::shown(dir, &path);
        let kept: String = text.chars().take(left).collect();
        let whole = kept.len() == text.len();
        left -= kept.chars().count();
        out.push_str(&words::doc(&name, &kept));
        if !whole {
            out.push_str(&words::cut(&name));
        }
    }
    out
}

/// `text` without its lines that only name another file (`@docs/rules.md`),
/// and the files they name. Not inside a code block.
fn without_imports(text: &str) -> (String, Vec<String>) {
    let (mut kept, mut named) = (Vec::new(), Vec::new());
    let mut code = false;
    for line in text.lines() {
        let t = line.trim();
        code ^= t.starts_with("```");
        match t.strip_prefix('@') {
            Some(p) if !code && !p.is_empty() && !p.contains(char::is_whitespace) => {
                named.push(p.to_owned());
            }
            _ => kept.push(line),
        }
    }
    (kept.join("\n"), named)
}

/// Whether the rules close this file to the Bot: then its prompt has none of it either.
async fn blocked(agent: &Agent, thread: &Thread, who: i64, path: &Path) -> bool {
    let call = GateCall {
        bot_id: who,
        thread_id: thread.id,
        turn_id: 0,
        step: 0,
        call_id: String::new(),
        tool: "read_file".into(),
        category: None,
        args: json!({ "path": path.display().to_string() }),
        stop: watch::channel(false).1,
    };
    agent.toolbox().gate().would_block(&call).await
}
