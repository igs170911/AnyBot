//! Tests of the evidence ledger projection.

use super::*;

// INV-tool-3
#[test]
fn a_change_whose_outcome_was_never_reported_is_open_until_checked() {
    let mut edit = file_run("edit_file", "a.txt", None, 1);
    edit.ok = false;
    edit.unseen = true;
    let ledger = Ledger::from_runs(&[edit]);
    assert_eq!(ledger.open.len(), 1);
    assert_eq!(ledger.open[0].target, "a.txt");
}

fn file_run(name: &str, path: &str, machine: Option<&str>, seq: u64) -> Run {
    Run {
        name: name.to_owned(),
        action: None,
        ok: true,
        pictured: false,
        path: Some(path.to_owned()),
        command: None,
        seq: Some(seq),
        call_id: Some(format!("c{seq}")),
        machine: machine.map(str::to_owned),
        truncated: false,
        unseen: false,
        no_effect: false,
        hash: None,
    }
}

// INV-rule-1
#[test]
fn same_path_on_another_machine_does_not_clear_host_effect() {
    let edit_host = file_run("edit_file", "a.txt", None, 1);
    let read_mac = file_run("read_file", "a.txt", Some("mac"), 2);
    let ledger = Ledger::from_runs(&[edit_host, read_mac]);
    assert_eq!(ledger.open.len(), 1);
    assert_eq!(ledger.open[0].machine, None);
    assert_eq!(ledger.open[0].revision, 1);
}

// INV-rule-1
#[test]
fn editing_the_same_file_again_bumps_revision_and_reopens_it() {
    let e1 = file_run("edit_file", "a.txt", None, 1);
    let r1 = file_run("read_file", "a.txt", None, 2);
    let e2 = file_run("edit_file", "a.txt", None, 3);
    let ledger = Ledger::from_runs(&[e1, r1, e2]);
    assert_eq!(ledger.effects.len(), 2);
    assert_eq!(ledger.effects[0].revision, 1);
    assert_eq!(ledger.effects[1].revision, 2);
    assert_eq!(ledger.open.len(), 1);
    assert_eq!(ledger.open[0].revision, 2);
    assert_eq!(
        ledger.open[0].evidence.as_ref().map(|e| e.event_seq),
        Some(3)
    );
}

// INV-rule-1
#[test]
fn a_truncated_check_cannot_clear_an_open_effect() {
    let edit = file_run("edit_file", "a.txt", None, 1);
    let mut read = file_run("read_file", "a.txt", None, 2);
    read.truncated = true;
    let ledger = Ledger::from_runs(&[edit, read]);
    assert_eq!(ledger.open.len(), 1);
    assert_eq!(ledger.checks[0].status, CheckStatus::Unknown);
}

// INV-rule-1
#[test]
fn an_unknown_tool_cannot_clear_an_open_effect() {
    let edit = file_run("edit_file", "a.txt", None, 1);
    let unknown = Run {
        name: "mystery_tool".to_owned(),
        action: None,
        ok: true,
        pictured: false,
        path: Some("a.txt".to_owned()),
        command: None,
        seq: Some(2),
        call_id: Some("c2".to_owned()),
        machine: None,
        truncated: false,
        unseen: false,
        no_effect: false,
        hash: None,
    };
    let ledger = Ledger::from_runs(&[edit, unknown]);
    assert_eq!(ledger.open.len(), 1);
}

fn tool_run(name: &str, action: Option<&str>, seq: u64) -> Run {
    let mut r = file_run(name, "x", None, seq);
    r.path = None;
    r.action = action.map(str::to_owned);
    r
}

fn command_run(command: &str, seq: u64) -> Run {
    let mut r = tool_run("shell", None, seq);
    r.command = Some(command.to_owned());
    r
}

// INV-rule-1
#[test]
fn a_command_that_shows_the_file_clears_it_and_records_a_passed_check() {
    let edit = file_run("edit_file", "a.txt", None, 1);
    let ledger = Ledger::from_runs(&[edit, command_run("cat a.txt", 2)]);
    assert!(ledger.open.is_empty());
    assert_eq!(ledger.checks.len(), 1);
    assert_eq!(ledger.checks[0].status, CheckStatus::Passed);
    assert_eq!(ledger.checks[0].effect_revision, Some(1));
    assert_eq!(ledger.checks[0].target, "a.txt");
}

// INV-rule-1
#[test]
fn a_truncated_command_leaves_the_effect_open_with_an_unknown_check() {
    let edit = file_run("edit_file", "a.txt", None, 1);
    let mut cmd = command_run("cat a.txt", 2);
    cmd.truncated = true;
    let ledger = Ledger::from_runs(&[edit, cmd]);
    assert_eq!(ledger.open.len(), 1);
    assert_eq!(ledger.checks[0].status, CheckStatus::Unknown);
}

// INV-rule-1
#[test]
fn a_command_naming_nothing_open_is_not_applicable() {
    let edit = file_run("edit_file", "a.txt", None, 1);
    let ledger = Ledger::from_runs(&[edit, command_run("echo a.txt", 2)]);
    assert_eq!(ledger.open.len(), 1);
    assert_eq!(ledger.checks.len(), 1);
    assert_eq!(ledger.checks[0].status, CheckStatus::NotApplicable);
    assert_eq!(ledger.checks[0].target, "echo a.txt");
    assert_eq!(ledger.checks[0].effect_revision, None);
}

// INV-rule-1
#[test]
fn a_picture_of_the_screen_clears_a_screen_change_on_the_same_machine_only() {
    let click = tool_run("computer", Some("click"), 1);
    let mut shot = tool_run("computer", Some("screenshot"), 2);
    shot.pictured = true;
    let ledger = Ledger::from_runs(&[click.clone(), shot.clone()]);
    assert!(ledger.open.is_empty());
    assert_eq!(ledger.checks[0].status, CheckStatus::Passed);
    assert_eq!(ledger.effects[0].kind, EffectKind::ExternalWrite);
    assert_eq!(ledger.effects[0].target, "screen");

    shot.machine = Some("mac".to_owned());
    let other = Ledger::from_runs(&[click.clone(), shot.clone()]);
    assert_eq!(other.open.len(), 1);

    shot.machine = None;
    shot.truncated = true;
    let truncated = Ledger::from_runs(&[click, shot]);
    assert_eq!(truncated.open.len(), 1);
    assert_eq!(truncated.checks[0].status, CheckStatus::Unknown);
}

// INV-rule-1
#[test]
fn a_look_without_a_subject_records_nothing() {
    let look = tool_run("web_fetch", None, 1);
    let ledger = Ledger::from_runs(&[look]);
    assert!(ledger.checks.is_empty());
    assert!(ledger.effects.is_empty());
}

// INV-rule-1
#[test]
fn a_page_look_clears_a_page_change_and_reads_are_read_only() {
    let click = tool_run("browser", Some("click"), 1);
    let read = tool_run("browser", Some("read"), 2);
    let ledger = Ledger::from_runs(&[click, read]);
    assert!(ledger.open.is_empty());
    assert_eq!(ledger.effects[0].target, "browser page");
    assert_eq!(ledger.checks[0].target, "browser page");
    assert_eq!(ledger.checks[0].effect_revision, Some(1));
}

// INV-rule-1
#[test]
fn effect_kinds_follow_the_tool() {
    let edit = file_run("edit_file", "a.txt", None, 1);
    let ledger = Ledger::from_runs(&[edit]);
    assert_eq!(ledger.effects[0].kind, EffectKind::ReversibleWrite);
    assert_eq!(
        super::effect_kind(&tool_run("read_file", None, 2)),
        EffectKind::ReadOnly
    );
    assert_eq!(
        super::effect_kind(&tool_run("shell", None, 3)),
        EffectKind::Unknown
    );
}

// INV-rule-1
#[test]
fn failed_looks_and_commands_record_failed_checks_and_leave_changes_open() {
    let edit = file_run("edit_file", "a.txt", None, 1);
    let mut read = file_run("read_file", "a.txt", None, 2);
    read.ok = false;
    let mut cmd = command_run("cat a.txt", 3);
    cmd.ok = false;
    let mut other = tool_run("mystery", None, 4);
    other.ok = false;
    let mut nopath = tool_run("read_file", None, 5);
    nopath.ok = false;
    let ledger = Ledger::from_runs(&[edit, read, cmd, other, nopath]);
    assert_eq!(ledger.open.len(), 1);
    assert_eq!(ledger.checks.len(), 3);
    assert!(
        ledger
            .checks
            .iter()
            .all(|c| c.status == CheckStatus::Failed)
    );
    assert_eq!(ledger.checks[0].target, "a.txt");
    assert_eq!(ledger.checks[1].target, "cat a.txt");
    assert_eq!(ledger.checks[2].target, "(no path)");
    assert_eq!(
        ledger.checks[0].evidence.as_ref().map(|e| e.event_seq),
        Some(2)
    );
}

// INV-rule-1
#[test]
fn a_failed_command_without_a_command_line_is_named_by_its_tool() {
    let mut cmd = tool_run("terminal", None, 1);
    cmd.ok = false;
    let ledger = Ledger::from_runs(&[cmd]);
    assert_eq!(ledger.checks[0].target, "terminal");
}
