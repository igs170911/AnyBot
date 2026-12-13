//! Property tests for the fixed "changed but never checked" rule (#689).

use super::{Kind, Run, Subject, subject, unverified};
use proptest::prelude::*;

fn run() -> impl Strategy<Value = Run> {
    (
        prop_oneof![
            Just(("shell", None)),
            Just(("terminal", None)),
            Just(("edit_file", None)),
            Just(("read_file", None)),
            Just(("list_dir", None)),
            Just(("browser", Some("click"))),
            Just(("browser", Some("read"))),
            Just(("computer", Some("type"))),
            Just(("computer", Some("screenshot"))),
            Just(("other_tool", None)),
        ],
        prop_oneof![Just(None), Just(Some("a.txt")), Just(Some("b.txt"))],
        prop_oneof![
            Just(None),
            Just(Some("cat a.txt")),
            Just(Some("echo ok")),
            Just(Some("cat b.txt")),
            Just(Some("echo a.txt")),
            Just(Some("printf a.txt")),
        ],
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(|((name, action), path, command, ok, pictured)| Run {
            name: name.to_owned(),
            action: action.map(str::to_owned),
            ok,
            pictured: pictured && name == "computer",
            path: path.map(str::to_owned),
            command: command.map(str::to_owned),
            seq: None,
            call_id: None,
            machine: None,
            truncated: false,
            unseen: false,
            no_effect: false,
            hash: None,
        })
}

fn is_change(r: &Run) -> bool {
    matches!(
        (r.name.as_str(), r.action.as_deref()),
        ("edit_file", _) | ("browser", Some("click")) | ("computer", Some("type"))
    )
}

/// A later call that checks the thing `s` is: the same file read back or listed, the same page read again,
/// the same screen photographed, or a command that names the file.
fn checks(r: &Run, s: &Subject) -> bool {
    if matches!(r.name.as_str(), "shell" | "terminal") {
        return s.kind == Kind::File
            && s.path.as_deref().is_some_and(|p| {
                r.command
                    .as_deref()
                    .is_some_and(|c| c.starts_with("cat ") && c.contains(p))
            });
    }
    if r.pictured && r.name == "computer" {
        return s.kind == Kind::Screen;
    }
    matches!(
        (r.name.as_str(), r.action.as_deref()),
        ("read_file" | "list_dir", _)
            | ("browser", Some("read"))
            | ("computer", Some("screenshot"))
    ) && subject(r).as_ref() == Some(s)
}

fn run_named(name: &str) -> Run {
    Run {
        name: name.to_owned(),
        action: None,
        ok: true,
        pictured: false,
        path: None,
        command: None,
        seq: None,
        call_id: None,
        machine: None,
        truncated: false,
        unseen: false,
        no_effect: false,
        hash: None,
    }
}

proptest! {
    // bug: cad8e2a6
    // INV-rule-1
    #[test]
    fn a_turn_is_unverified_exactly_when_a_change_has_no_check_of_its_own_thing_after_it(
        runs in proptest::collection::vec(run(), 0..8),
    ) {
        let ok: Vec<&Run> = runs.iter().filter(|r| r.ok).collect();
        let open = ok.iter().enumerate().any(|(i, r)| {
            if !is_change(r) || (r.pictured && r.name == "computer") {
                return false;
            }
            let Some(s) = subject(r) else {
                return false;
            };
            !ok[i + 1..].iter().any(|later| checks(later, &s))
        });
        prop_assert_eq!(unverified(&runs, "done"), open, "{:?}", runs);
    }

    // INV-rule-1
    #[test]
    fn writing_a_files_name_is_never_reading_it(
        name in "[a-z]{1,8}\\.txt",
        writer in prop_oneof![Just("echo"), Just("printf"), Just("printf '%s\\n'")],
    ) {
        let edit = Run {
            path: Some(name.clone()),
            ..run_named("edit_file")
        };
        let echo = Run {
            command: Some(format!("{writer} {name}")),
            ..run_named("shell")
        };
        prop_assert!(unverified(&[edit, echo], "done"));
    }

    // bug: cad8e2a6
    // INV-tool-6
    #[test]
    fn a_read_clears_an_edit_only_when_it_saw_what_the_edit_wrote(
        wrote in "[a-f0-9]{8}",
        saw in "[a-f0-9]{8}",
    ) {
        let edit = Run {
            hash: Some(wrote.clone()),
            ..run_named("edit_file")
        };
        let edit = Run {
            path: Some("a.txt".to_owned()),
            ..edit
        };
        let read = Run {
            path: Some("a.txt".to_owned()),
            hash: Some(saw.clone()),
            ..run_named("read_file")
        };
        prop_assert_eq!(unverified(&[edit, read], "done"), wrote != saw);
    }

    // INV-rule-1
    #[test]
    fn commands_alone_never_count_as_changing_anything(n in 0usize..5, terminal in any::<bool>(), ok in any::<bool>()) {
        let name = if terminal { "terminal" } else { "shell" };
        let runs: Vec<Run> = (0..n)
            .map(|_| Run { name: name.to_owned(), action: None, ok, pictured: false, path: None, command: Some("cat a.txt".to_owned()), seq: None, call_id: None, machine: None, truncated: false, unseen: false, no_effect: false, hash: None })
            .collect();
        prop_assert!(!unverified(&runs, "done"));
    }
}
