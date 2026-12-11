//! Whether a turn changed something and never checked it (09-2 FR-rule-18): read from what the
//! tools did, nothing else. The list of what changes things and what checks them is fixed here.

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
}

fn is_command(r: &Run) -> bool {
    matches!(r.name.as_str(), "shell" | "terminal")
}

/// Calls that change something: writing a file, a click, typing or sending on a page or on the screen.
/// A command is not one: most only look, and one that ends well is its own check (with the answer sent back
/// to look again, counting every command made nearly every turn go round once more).
fn changes(r: &Run) -> bool {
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
fn looks(r: &Run) -> bool {
    match r.name.as_str() {
        "read_file" | "list_dir" | "search" | "web_fetch" => true,
        "browser" => matches!(r.action.as_deref(), Some("read" | "screenshot" | "wait")),
        "computer" => matches!(r.action.as_deref(), Some("screenshot" | "zoom" | "wait")),
        _ => false,
    }
}

/// Whether the last change of the turn has no check after it and the answer does not say so.
/// A command that ends well after a change is the check of it (an exit code 0); a change on the screen that came back
/// with the picture after it was looked at already.
pub fn unverified(runs: &[Run], answer: &str) -> bool {
    let mut open = false;
    for r in runs.iter().filter(|r| r.ok) {
        if looks(r) || (is_command(r) && open) || (r.pictured && r.name == "computer") {
            open = false;
        } else if changes(r) {
            open = true;
        }
    }
    open && !words::UNVERIFIED_SAID.iter().any(|w| answer.contains(w))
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
        }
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
    fn reading_it_back_or_a_command_that_ends_well_is_the_check() {
        let edit = run("edit_file", None, true);
        assert!(!unverified(
            &[edit.clone(), run("read_file", None, true)],
            "ok"
        ));
        assert!(!unverified(&[edit.clone(), run("shell", None, true)], "ok"));
        assert!(
            unverified(&[edit.clone(), run("shell", None, false)], "ok"),
            "a failed check checks nothing"
        );
        // a command alone is not a change: it ends well or it says why
        assert!(!unverified(&[run("shell", None, true)], "ok"));
        assert!(!unverified(
            &[run("shell", None, true), run("shell", None, true)],
            "ok"
        ));
        // a change after the check opens it again
        assert!(unverified(
            &[edit.clone(), run("read_file", None, true), edit],
            "ok"
        ));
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
        let shell = run("edit_file", None, true);
        assert!(!unverified(&[shell, run("web_fetch", None, true)], "ok"));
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
