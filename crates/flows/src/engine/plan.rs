//! Which cards of a run can start now and which are left out: worked out
//! from the lines and the cards' states only (FR-wf-12, NFR-wf-2).

use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;

use crate::graph::{Edge, Graph, Kind, NodeId, Port};

/// What a run knows about one of its cards.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Seen {
    /// The card's state (`running`, `waiting`, `done`, …).
    pub state: String,
    /// The way a condition took.
    pub port: Option<Port>,
    /// What it handed on.
    pub output: String,
    /// Files it handed on.
    pub files: Vec<String>,
    /// The conversation a Bot worked in.
    pub thread_id: Option<i64>,
}

impl Seen {
    fn over(&self) -> bool {
        matches!(
            self.state.as_str(),
            "done" | "skipped" | "failed" | "stopped"
        )
    }
}

/// What to do next.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Plan {
    /// Cards to start now, in step order.
    pub ready: Vec<NodeId>,
    /// Cards no line leads to any more (a condition went the other way).
    pub skip: Vec<NodeId>,
    /// A card failed: start nothing new.
    pub failed: bool,
    /// A card waits for the person.
    pub waiting: bool,
}

enum Line {
    Live,
    Dead,
    Pending,
}

fn line(g: &Graph, seen: &BTreeMap<NodeId, Seen>, e: &Edge) -> Line {
    match seen.get(&e.from) {
        Some(s) if s.state == "done" => {
            let check = g
                .node(e.from)
                .is_some_and(|n| matches!(n.kind, Kind::Check { .. }));
            if !check || s.port == Some(e.way()) {
                Line::Live
            } else {
                Line::Dead
            }
        }
        Some(s) if s.over() => Line::Dead,
        _ => Line::Pending,
    }
}

/// The next step of a run: what can start (every line in is settled and at
/// least one is live) and what is left out (every line in is dead).
pub(crate) fn plan(g: &Graph, seen: &BTreeMap<NodeId, Seen>, busy: &BTreeSet<NodeId>) -> Plan {
    let mut seen = seen.clone();
    let mut out = Plan::default();
    for node in g.order() {
        let lines = g.lines_into(node);
        match seen.get(&node) {
            Some(s) if s.state == "failed" => out.failed = true,
            Some(s) if s.over() => {}
            Some(s) if s.state == "waiting" => out.waiting = true,
            _ if busy.contains(&node) || lines.is_empty() => {}
            _ => {
                let states: Vec<Line> = lines.iter().map(|e| line(g, &seen, e)).collect();
                if states.iter().any(|l| matches!(l, Line::Pending)) {
                    continue;
                }
                if states.iter().any(|l| matches!(l, Line::Live)) {
                    out.ready.push(node);
                } else {
                    out.skip.push(node);
                    let s = seen.entry(node).or_default();
                    s.state = "skipped".into();
                }
            }
        }
    }
    out
}

/// What a card starts with: the results of the live lines into it, joined
/// in the order of the cards they leave, and their files.
pub(crate) fn input(
    g: &Graph,
    seen: &BTreeMap<NodeId, Seen>,
    node: NodeId,
) -> (String, Vec<String>) {
    let mut texts = Vec::new();
    let mut files: Vec<String> = Vec::new();
    for e in g.lines_into(node) {
        if !matches!(line(g, seen, &e), Line::Live) {
            continue;
        }
        let Some(s) = seen.get(&e.from) else {
            continue;
        };
        if !s.output.trim().is_empty() {
            texts.push(s.output.trim_end().to_owned());
        }
        for f in &s.files {
            if !files.contains(f) {
                files.push(f.clone());
            }
        }
    }
    (texts.join("\n\n"), files)
}
