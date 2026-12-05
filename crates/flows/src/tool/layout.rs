//! Where the workflow tool puts cards and notes (FR-wf-23): a Bot's cards go
//! one after another from the trigger, left to right as the lines run, side
//! by side (one under another) where one card leads to several; a picture the
//! person arranged by hand is never laid out again.

use std::collections::HashMap;

use crate::graph::{Graph, NodeId, Note};

/// A card's size on the canvas (the web's `CARD_W`, `CARD_H`).
pub const CARD_W: f64 = 240.0;
/// A card's size on the canvas.
pub const CARD_H: f64 = 96.0;
/// From one card to the next along a line.
pub const COL: f64 = CARD_W + 80.0;
/// From one card to the one beside it.
pub const ROW: f64 = CARD_H + 40.0;
/// A sticky note's size (the web's `STICKY_SIZE`).
pub const STICKY_W: f64 = 200.0;
/// A sticky note's size.
pub const STICKY_H: f64 = 110.0;

/// How many lines each reachable card is from the trigger, the longest way.
fn depths(g: &Graph) -> HashMap<NodeId, usize> {
    let Some(t) = g.trigger().map(|n| n.id) else {
        return HashMap::new();
    };
    let mut depth = HashMap::from([(t, 0)]);
    // no circles, so this settles within one pass per card
    for _ in 0..g.nodes.len() {
        let mut moved = false;
        for e in &g.edges {
            if let Some(d) = depth.get(&e.from).copied()
                && depth.get(&e.to).is_none_or(|x| *x < d + 1)
            {
                depth.insert(e.to, d + 1);
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    depth
}

/// Lay the cards out tidily: the trigger at the left, each card one column
/// right of the farthest card leading to it, cards in the same column one
/// under another (in the order they stood); cards no line reaches go in a row
/// below. Notes stay where they are.
pub fn tidy(g: &mut Graph) {
    let depth = depths(g);
    let cols = depth.values().copied().max().unwrap_or(0);
    let mut placed: HashMap<NodeId, (f64, f64)> = HashMap::new();
    let mut bottom: f64 = 0.0;
    for col in 0..=cols {
        let mut here: Vec<(NodeId, f64)> = g
            .nodes
            .iter()
            .filter(|n| depth.get(&n.id) == Some(&col))
            .map(|n| (n.id, n.y))
            .collect();
        here.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        let k = here.len() as f64;
        for (i, (id, _)) in here.iter().enumerate() {
            let y = (i as f64 - (k - 1.0) / 2.0) * ROW;
            bottom = bottom.max(y);
            placed.insert(*id, (col as f64 * COL, y));
        }
    }
    let mut loose = 0.0;
    for n in &mut g.nodes {
        if let Some((x, y)) = placed.get(&n.id) {
            (n.x, n.y) = (*x, *y);
        } else {
            (n.x, n.y) = (loose, bottom + ROW * 2.0);
            loose += COL;
        }
    }
}

/// Whether the cards stand where [`tidy`] would put them (so a Bot's change
/// keeps a tidy picture tidy, and one the person arranged keeps their order).
pub fn is_tidy(g: &Graph) -> bool {
    let mut c = g.clone();
    tidy(&mut c);
    c.nodes == g.nodes
}

/// The step at the end of the main line: the last in run order that leads
/// nowhere (the trigger when there is none).
pub fn end(g: &Graph) -> NodeId {
    let order = g.order();
    order
        .iter()
        .rev()
        .find(|n| g.lines_out(**n).is_empty())
        .or(order.last())
        .copied()
        .or_else(|| g.trigger().map(|t| t.id))
        .unwrap_or(1)
}

fn overlaps(g: &Graph, x: f64, y: f64) -> bool {
    let card = g
        .nodes
        .iter()
        .any(|n| x < n.x + CARD_W && n.x < x + STICKY_W && y < n.y + CARD_H && n.y < y + STICKY_H);
    let note = g
        .notes
        .iter()
        .any(|n| (n.x - x).abs() < STICKY_W * 0.5 && (n.y - y).abs() < STICKY_H * 0.5);
    card || note
}

/// Where a new sticky note goes: under the card it is about, or right of
/// everything; moved down past anything already there.
pub fn note_spot(g: &Graph, near: Option<NodeId>) -> (f64, f64) {
    let (x, mut y) = match near.and_then(|id| g.node(id)) {
        Some(c) => (c.x, c.y + CARD_H + 24.0),
        None => (
            g.nodes.iter().map(|n| n.x).fold(0.0, f64::max) + COL,
            g.nodes.iter().map(|n| n.y).fold(0.0, f64::min),
        ),
    };
    while overlaps(g, x, y) {
        y += STICKY_H + 16.0;
    }
    (x, y)
}

/// A sticky note at `(x, y)`.
pub fn sticky(id: NodeId, (x, y): (f64, f64), text: &str, color: &str, author: &str) -> Note {
    Note {
        id,
        kind: crate::graph::NoteKind::Sticky,
        x,
        y,
        w: STICKY_W,
        h: STICKY_H,
        text: text.to_owned(),
        color: color.to_owned(),
        author: author.to_owned(),
        points: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{Edge, Kind, Node};

    fn card(id: NodeId, x: f64, y: f64) -> Node {
        Node {
            id,
            x,
            y,
            kind: Kind::Prompt {
                text: String::new(),
            },
        }
    }

    // FR-wf-23
    #[test]
    fn tidy_puts_each_card_right_of_the_farthest_one_before_it() {
        let mut g = Graph::new();
        g.nodes.extend([
            card(2, 9.0, 9.0),
            card(3, 0.0, 50.0),
            card(4, 0.0, 0.0),
            card(5, 3.0, 3.0),
        ]);
        g.edges = vec![
            Edge {
                from: 1,
                to: 2,
                port: None,
            },
            Edge {
                from: 1,
                to: 3,
                port: None,
            },
            Edge {
                from: 2,
                to: 4,
                port: None,
            },
            Edge {
                from: 3,
                to: 4,
                port: None,
            },
        ];
        tidy(&mut g);
        let at = |id| g.node(id).map(|n| (n.x, n.y)).unwrap_or_default();
        assert_eq!(at(4), (2.0 * COL, 0.0));
        assert_eq!((at(2).0, at(3).0), (COL, COL));
        assert_eq!(at(3).1 - at(2).1, ROW);
        // the loose card goes in a row below
        assert!(at(5).1 > ROW);
        assert!(is_tidy(&g));
        assert_eq!(end(&g), 4);
    }

    #[test]
    fn a_note_goes_under_its_card_and_past_what_is_there() {
        let mut g = Graph::new();
        let first = note_spot(&g, Some(1));
        assert_eq!(first, (0.0, CARD_H + 24.0));
        g.notes.push(sticky(2, first, "a", "yellow", "x"));
        let second = note_spot(&g, Some(1));
        assert!(second.1 >= first.1 + STICKY_H);
        assert_eq!(note_spot(&Graph::new(), None), (COL, 0.0));
    }
}
