//! The end of a Bot's work on a project (「寫程式」), before its answer stands: its types are checked
//! (`types.rs`), then the command the person set for the project runs (INV-after-1), then the Bot is
//! told once to look at a page it changed and never opened (INV-after-2).

use std::path::{Path, PathBuf};

use anybot_core::Run;
use anybot_provider::{Message, Role};
use anybot_store::Event;
use anybot_tools::paths;
use serde_json::{Value, json};

use crate::code_words as words;
use crate::error::Result;
use crate::project::AFTERCHECK as CALL;
use crate::turn::exec::Ran;
use crate::turn::machine::Phase;
use crate::turn::{Call, Turn};

#[cfg(test)]
mod tests;

/// How many times in one turn the Bot is sent back to a command that fails.
pub(super) const ROUNDS: usize = 3;
/// Seconds the command may take before it goes on in the background (then the Bot hears of its end).
const WAIT_S: u64 = 600;
/// How much of what it printed the Bot is told: the end, where the failures are.
const SAID_CHARS: usize = 4_000;
/// Files that are what a page looks like.
const PAGES: &[&str] = &[
    "html", "css", "scss", "sass", "less", "tsx", "jsx", "vue", "svelte", "astro",
];
/// Changed files named in a reminder.
const NAMED: usize = 5;

/// What the turn did to the project so far.
pub(super) struct Work {
    pub(super) runs: Vec<Run>,
    events: Vec<Event>,
    pub(super) dir: PathBuf,
    home: PathBuf,
}

/// The files changed since the engine last ran a kind of check.
#[derive(Debug, Default)]
pub(super) struct New {
    pub(super) files: Vec<PathBuf>,
    /// When the last of them changed.
    pub(super) last: Option<u64>,
    /// How often that check ran in this turn.
    pub(super) rounds: usize,
}

impl Work {
    /// The files of this computer changed since the last call whose id begins with `kind`: by the
    /// Bot itself, or brought back by its helpers.
    pub(super) fn since(&self, kind: &str) -> New {
        let ours = |r: &&Run| r.call_id.as_deref().is_some_and(|i| i.starts_with(kind));
        let checked = self.runs.iter().filter(ours).filter_map(|r| r.seq).max();
        let mut new = New {
            rounds: self.runs.iter().filter(ours).count(),
            ..New::default()
        };
        for (seq, file) in self.edits().chain(brought(&self.events)) {
            if Some(seq) > checked {
                new.last = new.last.max(Some(seq));
                if !new.files.contains(&file) {
                    new.files.push(file);
                }
            }
        }
        new
    }

    fn edits(&self) -> impl Iterator<Item = (u64, PathBuf)> {
        let here = |r: &&Run| r.name == "edit_file" && r.ok && r.machine.is_none();
        self.runs.iter().filter(here).filter_map(|r| {
            let path = paths::real_path(r.path.as_deref()?, &self.home, &self.dir);
            Some((r.seq?, path))
        })
    }

    /// Whether the Bot ran `command` itself after `since`, and it ended well.
    fn passed(&self, command: &str, since: Option<u64>) -> bool {
        self.runs.iter().any(|r| {
            r.name == "shell"
                && r.ok
                && r.seq > since
                && r.command.as_deref().map(str::trim) == Some(command)
        })
    }

    /// The changed files that show on a page, when no page was opened after the last of them.
    fn unseen_pages(&self) -> Vec<String> {
        let mut pages: Vec<(u64, PathBuf)> = self.edits().chain(brought(&self.events)).collect();
        pages.retain(|(_, f)| is_page(f));
        let last = pages.iter().map(|p| p.0).max();
        let mut shown = Vec::new();
        if last_look(&self.runs) > last {
            return shown;
        }
        for (_, file) in &pages {
            let name = paths::shown(&self.dir, file);
            if !shown.contains(&name) {
                shown.push(name);
            }
        }
        shown.truncate(NAMED);
        shown
    }
}

/// When a page was last looked at.
fn last_look(runs: &[Run]) -> Option<u64> {
    let look = |r: &&Run| {
        let looks = matches!(r.action.as_deref(), Some("open" | "read" | "screenshot"));
        r.name == "browser" && looks && r.ok
    };
    runs.iter().filter(look).filter_map(|r| r.seq).max()
}

/// The Bot was told to look at the page it changed and did: those edits have been checked, it is
/// not sent back over them once more.
pub(super) fn leave_out_seen_pages(runs: &mut Vec<Run>) {
    let looked = last_look(runs);
    let page = |r: &Run| r.path.as_deref().is_some_and(|p| is_page(Path::new(p)));
    runs.retain(|r| r.name != "edit_file" || !page(r) || r.seq > looked);
}

/// The files helpers brought back into the project, and when.
fn brought(events: &[Event]) -> impl Iterator<Item = (u64, PathBuf)> {
    events.iter().flat_map(|e| {
        let body: Value = serde_json::from_str(&e.data.body).unwrap_or_default();
        let files = body["detail"]["brought"].as_array().cloned();
        let files = files.into_iter().flatten();
        files.filter_map(move |f| Some((e.seq, PathBuf::from(f.as_str()?))))
    })
}

fn is_page(file: &Path) -> bool {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let ext = file.extension().unwrap_or_default().to_string_lossy();
    let test = [".test.", ".spec.", ".stories."]
        .iter()
        .any(|t| name.contains(t));
    PAGES.contains(&ext.to_lowercase().as_str()) && !test
}

/// The end of `text`, whole lines, `SAID_CHARS` at most; its first line (the exit code) stays.
fn end_of(text: &str) -> String {
    let total = text.chars().count();
    if total <= SAID_CHARS {
        return text.to_owned();
    }
    let first: String = text
        .lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(200)
        .collect();
    let tail: String = text.chars().skip(total - SAID_CHARS).collect();
    let tail = tail
        .split_once('\n')
        .map_or(tail.as_str(), |(_, rest)| rest);
    format!("{first}\n…\n{tail}")
}

impl Turn<'_> {
    /// The model says it is done: `Some` when something it changed in the project sends it back.
    pub(super) async fn check_work(&mut self) -> Result<Option<Phase>> {
        if self.project.is_empty() || self.cut.0 || *self.stop.borrow() {
            return Ok(None);
        }
        let db = self.agent.db();
        let dir = paths::project_dir(db, Some(self.thread.id)).await;
        let (Some(dir), Some(home)) = (dir, std::env::home_dir()) else {
            return Ok(None);
        };
        let events = db.turn_tool_events(self.thread.id, self.id).await?;
        let work = Work {
            runs: super::runs::runs_of(&events),
            events,
            dir,
            home,
        };
        if let Some(back) = self.check_types(&work).await? {
            return Ok(Some(back));
        }
        // a helper's copy has none of the installed packages; the Bot that sent it checks what comes back
        if crate::delegate::is_helper(self.agent, self.thread.id).await? {
            return Ok(None);
        }
        if let Some(back) = self.run_after(&work).await? {
            return Ok(Some(back));
        }
        self.look_after(&work).await
    }

    /// Run the command the person set for the project over what changed since it last ran.
    async fn run_after(&mut self, work: &Work) -> Result<Option<Phase>> {
        let new = work.since(CALL);
        if new.files.is_empty() || new.rounds >= ROUNDS {
            return Ok(None);
        }
        // a copy of the project has the command of the project
        let of = paths::copied_from(&work.dir).unwrap_or_else(|| work.dir.clone());
        let of = of.to_string_lossy().into_owned();
        let Some(command) = self.agent.db().project_check(of).await? else {
            return Ok(None);
        };
        let shell = self.tools.iter().any(|t| t.name() == "shell");
        if !shell || work.passed(&command, new.last) {
            return Ok(None);
        }
        let call = Call {
            id: format!("{CALL}{}-{}", self.id, self.step),
            name: "shell".to_owned(),
            args_json: json!({ "command": command, "timeout": WAIT_S }).to_string(),
        };
        let Ran::Result(text, true, ..) = self.run_one(&call).await? else {
            return Ok(None);
        };
        // the person may have said no to it: then there is nothing to mend
        if !self.failed_by_itself(&call.id).await? {
            return Ok(None);
        }
        let told = words::check_failed(&command, &end_of(&text));
        self.go_back(told).await.map(Some)
    }

    /// Whether the call `id` ran and failed (it was not refused).
    async fn failed_by_itself(&self, id: &str) -> Result<bool> {
        let db = self.agent.db();
        let events = db.turn_tool_events(self.thread.id, self.id).await?;
        Ok(events.iter().any(|e| {
            let body: Value = serde_json::from_str(&e.data.body).unwrap_or_default();
            e.data.kind == "tool.finished" && body["id"] == id && body["outcome"] == "failed"
        }))
    }

    /// Tell the Bot once to look at a page it changed and never opened, when it has a browser.
    async fn look_after(&mut self, work: &Work) -> Result<Option<Phase>> {
        let able = self.tools.iter().any(|t| t.name() == "browser");
        if !able || self.replies.told_to_look {
            return Ok(None);
        }
        let pages = work.unseen_pages();
        if pages.is_empty() {
            return Ok(None);
        }
        self.replies.told_to_look = true;
        self.go_back(words::look_at_page(&pages)).await.map(Some)
    }

    /// The answer does not stand yet: the Bot goes on, told `text`.
    pub(super) async fn go_back(&mut self, text: String) -> Result<Phase> {
        self.record_step().await?;
        self.emit("loop.hint", json!({ "text": text })).await?;
        self.messages.push(Message::text(Role::User, text));
        self.prompt_dirty = true;
        Ok(Phase::Prepare)
    }
}
