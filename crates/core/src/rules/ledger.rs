//! Typed evidence ledger projected from a turn's tool runs (Slice A1, INV-rule-1, INV-rule-2).
//! Tracks per-(machine, resource) effect revisions and which checks cleared them.

use std::collections::HashMap;

use super::verify::{Kind, Run, Subject, changes, is_command, looks, names, subject, target_name};

/// What kind of side effect a tool call can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectKind {
    ReadOnly,
    ReversibleWrite,
    ExternalWrite,
    Unknown,
}

/// How a tool call ended, as observed by the runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObservationStatus {
    Succeeded,
    Failed,
    Denied,
    Cancelled,
    Unknown,
}

/// Whether a check verified an effect revision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckStatus {
    Passed,
    Failed,
    Unknown,
    NotApplicable,
}

/// Reference back to the event that recorded an observation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceRef {
    pub event_seq: u64,
    pub call_id: Option<String>,
    pub machine: Option<String>,
    pub target: Option<String>,
}

/// One recorded side effect on a `(machine, target)` with a monotonically increasing revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectRecord {
    pub call_id: Option<String>,
    pub tool: String,
    pub machine: Option<String>,
    pub target: String,
    pub kind: EffectKind,
    pub revision: u32,
    pub status: ObservationStatus,
    pub evidence: Option<EvidenceRef>,
}

/// One recorded check against a `(machine, target)` and the effect revision it covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckRecord {
    pub call_id: Option<String>,
    pub tool: String,
    pub machine: Option<String>,
    pub target: String,
    pub effect_revision: Option<u32>,
    pub status: CheckStatus,
    pub evidence: Option<EvidenceRef>,
}

/// Projected evidence ledger for a turn: all effects, all checks, and still-open effects.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ledger {
    pub effects: Vec<EffectRecord>,
    pub checks: Vec<CheckRecord>,
    pub open: Vec<EffectRecord>,
}

impl Ledger {
    /// Rebuild the ledger deterministically from a turn's runs.
    #[must_use]
    pub fn from_runs(runs: &[Run]) -> Self {
        let mut effects = Vec::new();
        let mut checks = Vec::new();
        let mut open: Vec<(Subject, EffectRecord)> = Vec::new();
        let mut revisions: HashMap<(Option<String>, String), u32> = HashMap::new();

        for r in runs {
            if !r.ok {
                if r.unseen
                    && changes(r)
                    && let Some(s) = subject(r)
                {
                    apply_change(r, s, &mut revisions, &mut effects, &mut open);
                }
                record_non_ok(r, &mut checks);
                continue;
            }
            if is_command(r) {
                apply_command(r, &mut open, &mut checks);
            } else if r.pictured && r.name == "computer" {
                apply_pictured(r, &mut open, &mut checks);
            } else if looks(r) {
                apply_look(r, &mut open, &mut checks);
            } else if changes(r)
                && let Some(s) = subject(r)
            {
                apply_change(r, s, &mut revisions, &mut effects, &mut open);
            }
        }

        Self {
            effects,
            checks,
            open: open.into_iter().map(|(_, e)| e).collect(),
        }
    }
}

fn evidence_of(r: &Run, target: Option<String>) -> Option<EvidenceRef> {
    r.seq.map(|event_seq| EvidenceRef {
        event_seq,
        call_id: r.call_id.clone(),
        machine: r.machine.clone(),
        target,
    })
}

fn effect_kind(r: &Run) -> EffectKind {
    match r.name.as_str() {
        "edit_file" => EffectKind::ReversibleWrite,
        "browser" | "computer" if changes(r) => EffectKind::ExternalWrite,
        _ if looks(r) => EffectKind::ReadOnly,
        _ => EffectKind::Unknown,
    }
}

fn record_non_ok(r: &Run, checks: &mut Vec<CheckRecord>) {
    if !looks(r) && !is_command(r) {
        return;
    }
    let target = subject(r).map_or_else(
        || r.command.clone().unwrap_or_else(|| r.name.clone()),
        |s| target_name(&s),
    );
    checks.push(CheckRecord {
        call_id: r.call_id.clone(),
        tool: r.name.clone(),
        machine: r.machine.clone(),
        target: target.clone(),
        effect_revision: None,
        status: CheckStatus::Failed,
        evidence: evidence_of(r, Some(target)),
    });
}

fn apply_command(r: &Run, open: &mut Vec<(Subject, EffectRecord)>, checks: &mut Vec<CheckRecord>) {
    let status = if r.truncated {
        CheckStatus::Unknown
    } else {
        CheckStatus::Passed
    };
    let mut matched = false;
    open.retain(|(s, eff)| {
        if !names(r, s) {
            return true;
        }
        matched = true;
        checks.push(CheckRecord {
            call_id: r.call_id.clone(),
            tool: r.name.clone(),
            machine: r.machine.clone(),
            target: eff.target.clone(),
            effect_revision: Some(eff.revision),
            status,
            evidence: evidence_of(r, Some(eff.target.clone())),
        });
        status != CheckStatus::Passed
    });
    if !matched {
        let target = r.command.clone().unwrap_or_else(|| r.name.clone());
        checks.push(CheckRecord {
            call_id: r.call_id.clone(),
            tool: r.name.clone(),
            machine: r.machine.clone(),
            target: target.clone(),
            effect_revision: None,
            status: CheckStatus::NotApplicable,
            evidence: evidence_of(r, Some(target)),
        });
    }
}

fn apply_pictured(r: &Run, open: &mut Vec<(Subject, EffectRecord)>, checks: &mut Vec<CheckRecord>) {
    let status = if r.truncated {
        CheckStatus::Unknown
    } else {
        CheckStatus::Passed
    };
    open.retain(|(s, eff)| {
        if !(s.kind == Kind::Screen && s.machine == r.machine) {
            return true;
        }
        checks.push(CheckRecord {
            call_id: r.call_id.clone(),
            tool: r.name.clone(),
            machine: r.machine.clone(),
            target: eff.target.clone(),
            effect_revision: Some(eff.revision),
            status,
            evidence: evidence_of(r, Some(eff.target.clone())),
        });
        status != CheckStatus::Passed
    });
}

fn apply_look(r: &Run, open: &mut Vec<(Subject, EffectRecord)>, checks: &mut Vec<CheckRecord>) {
    let Some(s) = subject(r) else {
        return;
    };
    let status = if r.truncated {
        CheckStatus::Unknown
    } else {
        CheckStatus::Passed
    };
    let target = target_name(&s);
    let mut cleared_rev = None;
    open.retain(|(o, eff)| {
        if *o != s {
            return true;
        }
        cleared_rev = Some(eff.revision);
        status != CheckStatus::Passed
    });
    checks.push(CheckRecord {
        call_id: r.call_id.clone(),
        tool: r.name.clone(),
        machine: r.machine.clone(),
        target: target.clone(),
        effect_revision: cleared_rev,
        status,
        evidence: evidence_of(r, Some(target)),
    });
}

fn apply_change(
    r: &Run,
    s: Subject,
    revisions: &mut HashMap<(Option<String>, String), u32>,
    effects: &mut Vec<EffectRecord>,
    open: &mut Vec<(Subject, EffectRecord)>,
) {
    let target = target_name(&s);
    let rev = revisions
        .entry((r.machine.clone(), target.clone()))
        .and_modify(|v| *v += 1)
        .or_insert(1);
    let record = EffectRecord {
        call_id: r.call_id.clone(),
        tool: r.name.clone(),
        machine: r.machine.clone(),
        target: target.clone(),
        kind: effect_kind(r),
        revision: *rev,
        status: ObservationStatus::Succeeded,
        evidence: evidence_of(r, Some(target)),
    };
    effects.push(record.clone());
    open.retain(|(o, _)| *o != s);
    open.push((s, record));
}

#[cfg(test)]
mod tests {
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
}
