//! Unit tests for `order`.
use std::collections::BTreeSet;

use crate::graph::{Graph, Kind, Node, NodeId};

fn bot(id: NodeId) -> Node {
    Node {
        id,
        x: 0.0,
        y: 0.0,
        kind: Kind::Bot {
            bot: 1,
            task: String::new(),
            files: false,
        },
    }
}

/// trigger 1 → 2 → {3, 4} → 5
fn diamond() -> Graph {
    let mut g = Graph::new();
    g.nodes.extend([bot(2), bot(3), bot(4), bot(5)]);
    for (a, b) in [(1, 2), (2, 3), (2, 4), (3, 5), (4, 5)] {
        g.connect(a, b, None).unwrap();
    }
    g
}

// FR-wf-13
#[test]
fn cards_not_led_to_by_the_trigger_are_left_out() {
    let mut g = diamond();
    g.nodes.extend([bot(7), bot(8)]);
    g.connect(7, 8, None).unwrap();
    g.connect(7, 5, None).unwrap();
    assert_eq!(g.reachable(), BTreeSet::from([1, 2, 3, 4, 5]));
    assert_eq!(
        g.lines_into(5).iter().map(|e| e.from).collect::<Vec<_>>(),
        [3, 4]
    );
    assert!(!Graph::new().has_steps());
    assert!(g.has_steps());
}

// FR-wf-12, NFR-wf-2
#[test]
fn the_order_follows_the_lines_not_the_places() {
    let mut g = diamond();
    assert_eq!(g.order(), [1, 2, 3, 4, 5]);
    for (i, n) in g.nodes.iter_mut().enumerate() {
        n.x = 1000.0 - 97.0 * i as f64;
        n.y = (i as f64 * 31.0) % 7.0;
    }
    assert_eq!(g.order(), [1, 2, 3, 4, 5]);
}
