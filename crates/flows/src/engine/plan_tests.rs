//! Unit tests for `plan`.
use super::*;
use crate::engine::tests::{bot, card, diamond, graph};
use crate::graph::Judge;

fn at(states: &[(NodeId, &str)]) -> BTreeMap<NodeId, Seen> {
    states
        .iter()
        .map(|(n, s)| {
            let seen = Seen {
                state: (*s).into(),
                output: format!("out {n}"),
                ..Seen::default()
            };
            (*n, seen)
        })
        .collect()
}

// FR-wf-12
#[test]
fn both_branches_are_ready_together_and_the_join_waits() {
    let g = diamond();
    let p = plan(&g, &at(&[(1, "done"), (2, "done")]), &BTreeSet::new());
    assert_eq!(p.ready, [3, 4]);
    let p = plan(
        &g,
        &at(&[(1, "done"), (2, "done"), (3, "done")]),
        &BTreeSet::from([4]),
    );
    assert!(p.ready.is_empty(), "5 waits for 4");
    let all = at(&[(1, "done"), (2, "done"), (3, "done"), (4, "done")]);
    assert_eq!(plan(&g, &all, &BTreeSet::new()).ready, [5]);
    assert_eq!(input(&g, &all, 5).0, "out 3\n\nout 4");
}

// FR-wf-12, FR-wf-7
#[test]
fn the_way_not_taken_is_skipped_down_the_line() {
    let check = card(
        2,
        Kind::Check {
            judge: Judge::Bot { bot: 1 },
            condition: String::new(),
        },
    );
    let g = graph(
        vec![check, bot(3, 1), bot(4, 1), bot(5, 1)],
        &[
            (1, 2, None),
            (2, 3, Some(Port::Yes)),
            (3, 5, None),
            (2, 4, Some(Port::No)),
        ],
    );
    let mut seen = at(&[(1, "done"), (2, "done")]);
    if let Some(s) = seen.get_mut(&2) {
        s.port = Some(Port::No);
    }
    let p = plan(&g, &seen, &BTreeSet::new());
    assert_eq!((p.ready, p.skip), (vec![4], vec![3, 5]));
}

#[test]
fn a_failure_or_a_wait_is_reported() {
    let g = diamond();
    let p = plan(
        &g,
        &at(&[(1, "done"), (2, "done"), (3, "failed")]),
        &BTreeSet::new(),
    );
    assert!(p.failed);
    let p = plan(&g, &at(&[(1, "done"), (2, "waiting")]), &BTreeSet::new());
    assert!(p.waiting && p.ready.is_empty());
    let p = plan(
        &g,
        &at(&[(1, "done"), (2, "interrupted")]),
        &BTreeSet::new(),
    );
    assert_eq!(p.ready, [2], "a card a restart cut off starts again");
}
