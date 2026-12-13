//! Whether a turn changed something and never checked it (09-2 FR-rule-18): read from what the
//! tools did, nothing else. A check clears a change only for the thing it looked at: the same
//! file, the same page, the same screen. The list of what changes things and what checks them is fixed here.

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

/// Whether a command that ended well shows the file of `s` on the same machine: the only check a command can make of a change.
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
            if !r.truncated {
                open.retain(|o| !names(r, &o.subject));
            }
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
                open.retain(|o| o.subject != s || o.stuck);
            }
        } else if changes(r)
            && let Some(s) = subject(r)
        {
            match open.iter_mut().find(|o| o.subject == s) {
                Some(o) => {
                    if !r.no_effect {
                        o.stuck = false;
                    }
                }
                None => open.push(Open {
                    subject: s,
                    seq: r.seq,
                    stuck: r.no_effect,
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
/// A command that ends well checks only the file it names; a change on the screen that came back with the
/// picture after it was looked at already.
pub fn unverified(runs: &[Run], answer: &str) -> bool {
    !open_changes(runs).is_empty() && !words::UNVERIFIED_SAID.iter().any(|w| answer.contains(w))
}

#[cfg(test)]
mod bug_props_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn run(name: &str, action: Option<&str>, ok: bool) -> Run {
        Run {
            name: name.into(),
            action: action.map(str::to_owned),
            ok,
            pictured: false,
            path: None,
            command: None,
            seq: None,
            call_id: None,
            machine: None,
            truncated: false,
            unseen: false,
            no_effect: false,
        }
    }

    fn file(name: &str, path: &str) -> Run {
        Run {
            path: Some(path.into()),
            ..run(name, None, true)
        }
    }

    fn command(text: &str) -> Run {
        Run {
            command: Some(text.into()),
            ..run("shell", None, true)
        }
    }

    // INV-rule-1
    #[test]
    fn an_open_change_names_the_event_that_recorded_it() {
        let edit = Run {
            seq: Some(7),
            ..file("edit_file", "a.txt")
        };
        assert_eq!(
            open_changes(std::slice::from_ref(&edit)),
            vec![OpenChange {
                target: "a.txt".into(),
                seq: Some(7)
            }]
        );
        assert!(open_changes(&[edit, file("read_file", "a.txt")]).is_empty());
    }

    // FR-rule-18
    #[test]
    fn a_change_without_a_check_is_unverified_unless_the_answer_says_so() {
        let edit = run("edit_file", None, true);
        assert!(unverified(std::slice::from_ref(&edit), "done"));
        assert!(!unverified(
            std::slice::from_ref(&edit),
            "做好了。\n沒驗證：沒跑測試"
        ));
        assert!(
            !unverified(&[], "done"),
            "nothing changed, nothing to check"
        );
        assert!(
            !unverified(&[run("edit_file", None, false)], "done"),
            "a failed change changed nothing"
        );
    }

    // FR-rule-18
    #[test]
    fn reading_it_back_is_the_check_of_that_file() {
        let edit = file("edit_file", "a.txt");
        assert!(!unverified(
            &[edit.clone(), file("read_file", "a.txt")],
            "ok"
        ));
        assert!(
            unverified(&[edit.clone(), run("read_file", None, false)], "ok"),
            "a failed check checks nothing"
        );
        // a change after the check opens it again
        assert!(unverified(
            &[edit.clone(), file("read_file", "a.txt"), edit],
            "ok"
        ));
    }

    // INV-rule-1
    #[test]
    fn a_check_of_another_file_does_not_check_the_change() {
        let edit = file("edit_file", "a.txt");
        assert!(unverified(
            &[edit.clone(), file("read_file", "b.txt")],
            "ok"
        ));
        assert!(unverified(&[edit, run("read_file", None, true)], "ok"));
    }

    // INV-rule-1
    #[test]
    fn a_command_checks_only_the_file_it_names() {
        let edit = file("edit_file", "a.txt");
        assert!(unverified(&[edit.clone(), command("echo ok")], "ok"));
        assert!(unverified(&[edit.clone(), command("cat b.txt")], "ok"));
        assert!(!unverified(&[edit.clone(), command("cat a.txt")], "ok"));
        assert!(
            unverified(
                &[
                    edit,
                    Run {
                        ok: false,
                        ..command("cat a.txt")
                    }
                ],
                "ok"
            ),
            "a failed command checks nothing"
        );
        // a command alone is not a change: it ends well or it says why
        assert!(!unverified(&[command("echo ok")], "ok"));
        assert!(!unverified(&[command("echo ok"), command("pwd")], "ok"));
    }

    // INV-tool-5
    #[test]
    fn a_click_that_changed_nothing_is_not_cleared_by_looking_at_the_page() {
        let click = Run {
            no_effect: true,
            ..run("browser", Some("click"), true)
        };
        assert!(unverified(
            &[click.clone(), run("browser", Some("read"), true)],
            "ok"
        ));
        let effective = run("browser", Some("click"), true);
        assert!(unverified(&[click.clone(), effective.clone()], "ok"));
        assert!(!unverified(
            &[click, effective, run("browser", Some("read"), true)],
            "ok"
        ));
        assert!(!unverified(
            &[
                run("browser", Some("click"), true),
                run("browser", Some("read"), true)
            ],
            "ok"
        ));
    }

    // INV-rule-1
    #[test]
    fn an_echo_that_names_the_file_does_not_check_it() {
        let edit = file("edit_file", "a.txt");
        assert!(unverified(&[edit.clone(), command("echo a.txt")], "ok"));
        assert!(unverified(
            &[edit.clone(), command("printf '%s\n' a.txt")],
            "ok"
        ));
        assert!(unverified(
            &[edit.clone(), command("echo a.txt | cat")],
            "ok"
        ));
        assert!(!unverified(
            &[edit.clone(), command("cat a.txt | wc -l")],
            "ok"
        ));
        assert!(!unverified(&[edit, command("FOO=1 sed -n 1p a.txt")], "ok"));
    }

    // INV-rule-1
    #[test]
    fn every_change_needs_its_own_check() {
        let a = file("edit_file", "a.txt");
        let b = file("edit_file", "b.txt");
        assert!(unverified(
            &[a.clone(), b.clone(), file("read_file", "a.txt")],
            "ok"
        ));
        assert!(!unverified(
            &[a, b, file("read_file", "a.txt"), file("read_file", "b.txt")],
            "ok"
        ));
    }

    // INV-rule-1
    #[test]
    fn a_listing_or_a_web_page_is_not_the_check_of_a_file() {
        let edit = file("edit_file", "a.txt");
        assert!(unverified(
            &[edit.clone(), run("list_dir", None, true)],
            "ok"
        ));
        assert!(unverified(&[edit, run("web_fetch", None, true)], "ok"));
    }

    // FR-rule-18
    #[test]
    fn a_page_is_checked_by_reading_it_again() {
        let click = run("browser", Some("click"), true);
        assert!(unverified(std::slice::from_ref(&click), "ok"));
        assert!(!unverified(
            &[click, run("browser", Some("read"), true)],
            "ok"
        ));
        assert!(
            !unverified(&[run("browser", Some("open"), true)], "ok"),
            "opening a page changes nothing"
        );
    }

    // FR-rule-18
    #[test]
    fn the_screen_is_checked_by_looking_at_it_again() {
        for act in ["click", "type", "key", "drag", "batch"] {
            let c = run("computer", Some(act), true);
            assert!(unverified(std::slice::from_ref(&c), "ok"), "{act}");
            for look in ["screenshot", "zoom", "wait"] {
                assert!(
                    !unverified(&[c.clone(), run("computer", Some(look), true)], "ok"),
                    "{act} then {look}"
                );
            }
        }
        assert!(!unverified(&[run("computer", Some("scroll"), true)], "ok"));
        assert!(!unverified(&[run("computer", Some("hover"), true)], "ok"));
        // opening an app changes nothing of the person's
        assert!(!unverified(
            &[run("computer", Some("open_app"), true)],
            "ok"
        ));
        let press = run("browser", Some("press"), true);
        assert!(unverified(std::slice::from_ref(&press), "ok"));
        assert!(!unverified(
            &[press, run("browser", Some("wait"), true)],
            "ok"
        ));
    }

    // FR-rule-18
    #[test]
    fn a_step_on_the_screen_that_came_back_with_its_picture_was_looked_at() {
        for act in ["click", "type", "key", "drag", "batch"] {
            let seen = Run {
                pictured: true,
                ..run("computer", Some(act), true)
            };
            assert!(!unverified(std::slice::from_ref(&seen), "ok"), "{act}");
            // a change after it opens the check again
            let edit = run("edit_file", None, true);
            assert!(unverified(&[seen, edit], "ok"), "{act}");
        }
    }
}
