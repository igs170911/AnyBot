//! Tests of the rule that a change is checked by a later check of the same thing (INV-rule-1, INV-tool-5, INV-tool-6).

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
        hash: None,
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

// INV-tool-6
#[test]
fn a_read_of_other_content_does_not_check_an_edit() {
    let edit = Run {
        hash: Some("new".into()),
        ..file("edit_file", "a.txt")
    };
    let stale = Run {
        hash: Some("old".into()),
        ..file("read_file", "a.txt")
    };
    let fresh = Run {
        hash: Some("new".into()),
        ..file("read_file", "a.txt")
    };
    assert!(unverified(&[edit.clone(), stale], "ok"));
    assert!(!unverified(&[edit, fresh], "ok"));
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

// INV-rule-1
#[test]
fn the_projects_tests_check_the_code_changed_before_them() {
    let edit = file("edit_file", "src/add.mjs");
    let cut = Run {
        truncated: true,
        ..command("npm test")
    };
    assert!(!unverified(&[edit.clone(), command("npm test")], "ok"));
    assert!(!unverified(&[edit.clone(), cut], "ok"), "0 says it all");
    let failed = Run {
        ok: false,
        ..command("npm test")
    };
    for not in [command("npm test | tail"), failed] {
        assert!(unverified(&[edit.clone(), not], "ok"));
    }
    assert!(
        unverified(&[command("npm test"), edit.clone()], "ok"),
        "changed after it"
    );
    let away = Run {
        machine: Some("2".into()),
        ..command("npm test")
    };
    assert!(unverified(&[edit, away], "ok"), "another machine");
}
