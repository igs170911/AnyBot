//! Which cards a run reaches and the order they are numbered in: only the
//! lines count, never where a card sits (FR-wf-12, 13; NFR-wf-2).

use std::collections::{BTreeMap, BTreeSet};

use super::{Edge, Graph, NodeId};

#[cfg(test)]
#[path = "order_tests.rs"]
mod tests;

impl Graph {
    /// The cards the trigger leads to, the trigger included (FR-wf-13).
    pub fn reachable(&self) -> BTreeSet<NodeId> {
        let Some(t) = self.trigger() else {
            return BTreeSet::new();
        };
        let mut seen = BTreeSet::from([t.id]);
        let mut todo = vec![t.id];
        while let Some(at) = todo.pop() {
            for e in self.edges.iter().filter(|e| e.from == at) {
                if self.node(e.to).is_some() && seen.insert(e.to) {
                    todo.push(e.to);
                }
            }
        }
        seen
    }

    /// The reachable cards, each after every card leading to it; among cards
    /// free at the same time the lower number first. The trigger is first, so
    /// a card's place in this list is its step number.
    pub fn order(&self) -> Vec<NodeId> {
        let live = self.reachable();
        let mut waiting: BTreeMap<NodeId, usize> = live.iter().map(|&n| (n, 0)).collect();
        for e in self.live_edges(&live) {
            if let Some(n) = waiting.get_mut(&e.to) {
                *n += 1;
            }
        }
        let mut free: BTreeSet<NodeId> = waiting
            .iter()
            .filter(|(_, n)| **n == 0)
            .map(|(id, _)| *id)
            .collect();
        let mut out = Vec::with_capacity(live.len());
        while let Some(at) = free.pop_first() {
            out.push(at);
            for e in self.live_edges(&live).filter(|e| e.from == at) {
                if let Some(n) = waiting.get_mut(&e.to) {
                    *n -= 1;
                    if *n == 0 {
                        free.insert(e.to);
                    }
                }
            }
        }
        out
    }

    /// Whether a run has anything to do after its trigger.
    pub fn has_steps(&self) -> bool {
        self.reachable().len() > 1
    }

    /// The lines into `id` from reachable cards, by the number of the card
    /// they leave (the order results are joined in).
    pub fn lines_into(&self, id: NodeId) -> Vec<Edge> {
        let live = self.reachable();
        let mut v: Vec<Edge> = self.live_edges(&live).filter(|e| e.to == id).collect();
        v.sort_by_key(|e| e.from);
        v
    }

    /// The lines out of `id`.
    pub fn lines_out(&self, id: NodeId) -> Vec<Edge> {
        self.edges
            .iter()
            .filter(|e| e.from == id)
            .copied()
            .collect()
    }

    fn live_edges<'a>(&'a self, live: &'a BTreeSet<NodeId>) -> impl Iterator<Item = Edge> + 'a {
        self.edges
            .iter()
            .filter(|e| live.contains(&e.from) && live.contains(&e.to))
            .copied()
    }
}
