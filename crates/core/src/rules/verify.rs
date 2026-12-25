//! Whether a turn changed something and never checked it (09-2 FR-rule-18): read from what the
//! tools did, nothing else. A check clears a change only for the thing it looked at: the same
//! file, the same page, the same screen. The list of what changes things and what checks them is fixed here.

mod tested;

use super::words;

/// One tool call of the turn, as it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// The tool.
    pub name: String,
    /// For `browser`, its action.
    pub action: Option<String>,
    /// Whether it ended well (a command that exited with 0).
    pub ok: bool,
    /// It came back with a picture of the screen after it: a change that is its own look (#697).
    pub pictured: bool,
    /// The file the call worked on (its `path` argument), as the model wrote it.
    pub path: Option<String>,
    /// The command a `shell` or `terminal` call ran, as the model wrote it.
    pub command: Option<String>,
    /// The event that recorded how the call ended, when the record has one (INV-rule-2).
    pub seq: Option<u64>,
    /// The tool call id, when the record has one.
    pub call_id: Option<String>,
    /// The machine the call ran on (`None` for the host).
    pub machine: Option<String>,
    /// Whether the tool result was truncated (a truncated check cannot verify a change).
    pub truncated: bool,
    /// The outcome was never reported (an external agent's call that never came back): it may have changed things.
    pub unseen: bool,
    /// A page step that left the page as it was: it did not make the change it was for (INV-tool-5).
    pub no_effect: bool,
    /// The content hash of the file the call left (an edit) or saw (a read); a read clears an edit only
    /// when they match (INV-tool-6). `None` when the call says nothing about content.
    pub hash: Option<String>,
}

/// A change the turn made that no later check cleared: what it touched, and the event that recorded it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenChange {
    /// A file path, `browser page`, or `screen`.
    pub target: String,
    /// The event that recorded the change, when the record has one.
    pub seq: Option<u64>,
}

/// What a change touched, so that only a check of the same thing clears it (INV-rule-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Subject {
    pub(super) kind: Kind,
    pub(super) path: Option<String>,
    pub(super) machine: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    File,
    Page,
    Screen,
}

pub(super) fn subject(r: &Run) -> Option<Subject> {
    let kind = match r.name.as_str() {
        "edit_file" | "read_file" | "list_dir" | "search" => Kind::File,
        "browser" => Kind::Page,
        "computer" => Kind::Screen,
        _ => return None,
    };
    let path = match kind {
        Kind::File => r.path.as_deref().map(normal_path),
        Kind::Page | Kind::Screen => None,
    };
    Some(Subject {
        kind,
        path: path.map(str::to_owned),
        machine: r.machine.clone(),
    })
}

fn normal_path(p: &str) -> &str {
    p.trim_start_matches("./")
}

pub(super) fn is_command(r: &Run) -> bool {
    matches!(r.name.as_str(), "shell" | "terminal")
}

/// Programs that show what a file says. `echo` and `printf` only say what they were given, so a
/// command that merely writes the file's name checks nothing.
const READS: &[&str] = &[
    "cat",
    "head",
    "tail",
    "sed",
    "awk",
    "grep",
    "rg",
    "diff",
    "cmp",
    "wc",
    "sha256sum",
    "md5sum",
    "stat",
    "less",
    "more",
    "nl",
];

/// Whether one piece of a command (split at `|`, `;`, `&` or a line break) shows the file `path`.
fn shows(piece: &str, path: &str) -> bool {
    let program = piece
        .split_whitespace()
        .find(|w| !w.contains('='))
        .and_then(|w| w.rsplit('/').next());
    program.is_some_and(|p| READS.contains(&p)) && piece.contains(path)
}

/// Whether a command that ended well checked the change of `s`: it showed the file (all of it: what was cut
/// off was not seen), or it ran the project's tests over the code, where the ending says it all.
pub(super) fn command_checks(r: &Run, s: &Subject) -> bool {
    (!r.truncated && names(r, s)) || passes(r, s)
}

/// Whether it ran the project's own checks after a change of code on the same machine.
fn passes(r: &Run, s: &Subject) -> bool {
    match (s.kind, s.path.as_deref(), r.command.as_deref()) {
        (Kind::File, Some(path), Some(command)) => {
            r.machine == s.machine && !path.is_empty() && tested::tested(command, path)
        }
        _ => false,
    }
}

/// Whether a command shows the file of `s` on the same machine.
pub(super) fn names(r: &Run, s: &Subject) -> bool {
    if r.machine != s.machine {
        return false;
    }
    let (Kind::File, Some(path), Some(command)) = (s.kind, s.path.as_deref(), r.command.as_deref())
    else {
        return false;
    };
    !path.is_empty()
        && command
            .split(['|', ';', '&', '\n'])
            .any(|piece| shows(piece, path))
}

/// Calls that change something: writing a file, a click, typing or sending on a page or on the screen.
/// A command is not one: most only look, and one that ends well is its own check (with the answer sent back
/// to look again, counting every command made nearly every turn go round once more).
pub(super) fn changes(r: &Run) -> bool {
    match r.name.as_str() {
        "edit_file" => true,
        "browser" => matches!(
            r.action.as_deref(),
            Some("click" | "type" | "press" | "submit" | "upload")
        ),
        "computer" => matches!(
            r.action.as_deref(),
            Some("click" | "type" | "key" | "drag" | "long_press" | "batch")
        ),
        _ => false,
    }
}

/// Calls that look at the result: reading a file back, looking at a folder, reading or
/// photographing a page again.
pub(super) fn looks(r: &Run) -> bool {
    match r.name.as_str() {
        "read_file" | "list_dir" | "search" | "web_fetch" => true,
        "browser" => matches!(r.action.as_deref(), Some("read" | "screenshot" | "wait")),
        "computer" => matches!(r.action.as_deref(), Some("screenshot" | "zoom" | "wait")),
        _ => false,
    }
}

/// The changes of the turn that no later check cleared, oldest first. A page step that changed nothing
/// stays open until a step on that page does change something: looking at the same page clears nothing (INV-tool-5).
pub fn open_changes(runs: &[Run]) -> Vec<OpenChange> {
    let mut open: Vec<Open> = Vec::new();
    for r in runs.iter().filter(|r| r.ok) {
        if is_command(r) {
            open.retain(|o| !command_checks(r, &o.subject));
        } else if r.pictured && r.name == "computer" {
            if !r.truncated {
                open.retain(|o| {
                    !(o.subject.kind == Kind::Screen && o.subject.machine == r.machine)
                });
            }
        } else if looks(r) {
            if !r.truncated
                && let Some(s) = subject(r)
            {
                open.retain(|o| o.subject != s || o.stuck || !saw_same(&o.hash, &r.hash));
            }
        } else if changes(r)
            && let Some(s) = subject(r)
        {
            match open.iter_mut().find(|o| o.subject == s) {
                Some(o) => {
                    o.hash = r.hash.clone();
                    if !r.no_effect {
                        o.stuck = false;
                    }
                }
                None => open.push(Open {
                    subject: s,
                    seq: r.seq,
                    stuck: r.no_effect,
                    hash: r.hash.clone(),
                }),
            }
        }
    }
    open.into_iter()
        .map(|o| OpenChange {
            target: target_name(&o.subject),
            seq: o.seq,
        })
        .collect()
}

/// A change no check has cleared yet: what it touched, the event that recorded it, and whether
/// the step that opened it changed nothing (so only a step that does change something can settle it).
struct Open {
    subject: Subject,
    seq: Option<u64>,
    stuck: bool,
    /// The content the change left, when the call said.
    hash: Option<String>,
}

/// Whether what a read saw is what the change left. A call that says nothing about content matches.
fn saw_same(left: &Option<String>, seen: &Option<String>) -> bool {
    match (left, seen) {
        (Some(a), Some(b)) => a == b,
        _ => true,
    }
}

pub(super) fn target_name(s: &Subject) -> String {
    match (s.kind, &s.path) {
        (Kind::File, Some(path)) => path.clone(),
        (Kind::File, None) => "(no path)".to_owned(),
        (Kind::Page, _) => "browser page".to_owned(),
        (Kind::Screen, _) => "screen".to_owned(),
    }
}

/// Whether a change of the turn has no check of the same thing after it, and the answer does not say so.
/// A command that ends well checks only the file it names, or the code when it runs the project's tests; a change on the screen that came back with the
/// picture after it was looked at already.
pub fn unverified(runs: &[Run], answer: &str) -> bool {
    !open_changes(runs).is_empty() && !words::UNVERIFIED_SAID.iter().any(|w| answer.contains(w))
}

#[cfg(test)]
mod bug_props_tests;

#[cfg(test)]
mod tests;
