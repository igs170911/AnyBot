//! The step a tool call is for (S-6): its kind, what it is about, the earlier step it builds on and the criteria
//! it serves. All of it comes from the call's name and arguments and the steps before it, so the model says none of
//! it and no model call is needed.

use serde_json::{Value, json};

use crate::looks::only_looks;

/// What a step does: look at something, change something, look again at what a change touched, or hand a file over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Observe,
    Act,
    Verify,
    Deliver,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Observe => "observe",
            Self::Act => "act",
            Self::Verify => "verify",
            Self::Deliver => "deliver",
        }
    }
}

/// A step that ran earlier in the turn, and the place in the event log where it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    pub id: String,
    pub kind: Kind,
    pub target: Option<String>,
    pub ended_at: Option<u64>,
}

/// The step of one call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Intent {
    pub kind: Kind,
    pub target: Option<String>,
    pub depends_on: Vec<String>,
    pub criterion_ids: Vec<String>,
    pub evidence_refs: Vec<String>,
}

impl Intent {
    pub fn to_json(&self, id: &str) -> Value {
        json!({
            "id": id,
            "kind": self.kind.as_str(),
            "target": self.target,
            "depends_on": self.depends_on,
            "criterion_ids": self.criterion_ids,
            "evidence_refs": self.evidence_refs,
        })
    }
}

/// The step of `name(args)` after `earlier` steps, with `criteria` criteria in the work notes.
///
/// A call on a path or address that an earlier act changed is a verify of that act when it only looks, and a
/// deliver when it sends a file. The latest such act is what it depends on, and a verify or deliver points at the
/// event that ended it.
pub fn intent(name: &str, args: &Value, criteria: usize, earlier: &[Ran]) -> Intent {
    let target = target_of(args);
    let last_act = target.as_deref().and_then(|t| {
        earlier
            .iter()
            .rev()
            .find(|r| r.kind == Kind::Act && r.target.as_deref() == Some(t))
    });
    let kind = if name == "send_file" {
        Kind::Deliver
    } else if !only_looks(name, args) {
        Kind::Act
    } else if last_act.is_some() {
        Kind::Verify
    } else {
        Kind::Observe
    };
    let evidence_refs = match (kind, last_act.and_then(|a| a.ended_at)) {
        (Kind::Verify | Kind::Deliver, Some(seq)) => vec![format!("event:{seq}")],
        _ => Vec::new(),
    };
    Intent {
        kind,
        target,
        depends_on: last_act.map(|a| a.id.clone()).into_iter().collect(),
        criterion_ids: (1..=criteria).map(|i| format!("c{i}")).collect(),
        evidence_refs,
    }
}

fn target_of(args: &Value) -> Option<String> {
    ["path", "url"]
        .iter()
        .find_map(|k| args.get(*k).and_then(Value::as_str))
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod props_tests;

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn act(id: &str, target: &str, ended_at: u64) -> Ran {
        Ran {
            id: id.into(),
            kind: Kind::Act,
            target: Some(target.into()),
            ended_at: Some(ended_at),
        }
    }

    // INV-step-2
    #[test]
    fn a_call_is_an_observation_when_it_only_looks_and_an_act_otherwise() {
        assert_eq!(
            intent("read_file", &json!({ "path": "a" }), 0, &[]).kind,
            Kind::Observe
        );
        assert_eq!(
            intent("edit_file", &json!({ "path": "a" }), 0, &[]).kind,
            Kind::Act
        );
        assert_eq!(
            intent("anybot", &json!({ "method": "GET" }), 0, &[]).kind,
            Kind::Observe
        );
        assert_eq!(
            intent("anybot", &json!({ "method": "POST" }), 0, &[]).kind,
            Kind::Act
        );
    }

    // INV-step-3
    #[test]
    fn a_look_at_what_an_act_changed_verifies_it_and_points_at_the_act() {
        let earlier = [act("c1", "a.txt", 40)];
        let step = intent("read_file", &json!({ "path": "a.txt" }), 2, &earlier);
        assert_eq!(step.kind, Kind::Verify);
        assert_eq!(step.depends_on, ["c1"]);
        assert_eq!(step.evidence_refs, ["event:40"]);
        assert_eq!(step.criterion_ids, ["c1", "c2"]);
        let other = intent("read_file", &json!({ "path": "b.txt" }), 0, &earlier);
        assert_eq!(
            (other.kind, other.depends_on.is_empty()),
            (Kind::Observe, true)
        );
    }

    // INV-step-3
    #[test]
    fn sending_a_file_is_a_deliver_of_the_act_that_wrote_it() {
        let earlier = [act("c1", "out.pdf", 7)];
        let step = intent("send_file", &json!({ "path": "out.pdf" }), 0, &earlier);
        assert_eq!(
            (step.kind, step.evidence_refs),
            (Kind::Deliver, vec!["event:7".to_owned()])
        );
        assert_eq!(
            intent("send_file", &json!({ "path": "x" }), 0, &[]).kind,
            Kind::Deliver
        );
    }

    #[test]
    fn a_call_with_no_path_or_address_depends_on_nothing() {
        let earlier = [act("c1", "a.txt", 1)];
        let step = intent("work_notes", &json!({ "notes": "x" }), 0, &earlier);
        assert_eq!(
            (step.kind, step.target, step.depends_on.len()),
            (Kind::Act, None, 0)
        );
    }
}
