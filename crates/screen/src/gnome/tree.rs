//! The elements of one window, many nodes asked at once: only what shows of it (a page's part that is scrolled away and
//! the tabs behind are not walked), or everything when one name is looked for.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::task::JoinSet;
use zbus::Connection;

use super::Want;
use crate::atspi::{self, Obj, States};
use crate::backend::Rect;
use crate::table::is_operable;

/// The most nodes asked at once.
const AT_ONCE: usize = 48;
/// The most nodes walked and the longest it may take: for what shows, and for one name in all of it. What was read by
/// then is used.
const LOOK: (usize, Duration) = (5000, Duration::from_millis(2000));
const FIND: (usize, Duration) = (12000, Duration::from_millis(4000));

/// One node of the tree.
struct Node {
    role: String,
    name: String,
    about: String,
    states: States,
    /// Its place in the program's own coordinates.
    rect: Rect,
    value: String,
    web: bool,
}

/// The elements of `top` in the shape of the driver's, moved by `origin`; what is under one of `over` is left out.
pub(super) async fn read(
    bus: &Connection,
    top: &Obj,
    want: Want<'_>,
    origin: (i32, i32),
    over: &[Rect],
) -> Vec<Value> {
    // GTK 4 says where a thing is in its window only when asked that way
    let coords = atspi::coords_of(bus, top).await;
    let nodes = walk(bus, top, want, coords).await;
    let wanted = |n: &Node| match want {
        Want::Showing => n.states.has(atspi::SHOWING),
        Want::Named(name) => n.name.to_lowercase().contains(&name.trim().to_lowercase()),
    };
    nodes
        .iter()
        .filter(|n| wanted(n))
        .map(|n| (n, moved(n.rect, origin)))
        .filter(|(_, r)| {
            let (x, y) = r.center();
            !over.iter().any(|o| o.contains(x, y))
        })
        .map(|(n, r)| element(n, r))
        .collect()
}

fn moved(r: Rect, by: (i32, i32)) -> Rect {
    Rect {
        x: r.x.saturating_add(by.0),
        y: r.y.saturating_add(by.1),
        ..r
    }
}

fn element(n: &Node, r: Rect) -> Value {
    let on = n.states.has(atspi::ENABLED) || n.states.has(atspi::SENSITIVE);
    let showing = n.states.has(atspi::SHOWING);
    json!({
        "role": n.role, "label": n.name, "value": n.value, "in_web_content": n.web,
        "description": if showing { n.about.as_str() } else { "off-screen" },
        "frame": {"x": r.x, "y": r.y, "w": r.w, "h": r.h},
        "enabled": on || !is_operable(&n.role),
        "focused": n.states.has(atspi::FOCUSED),
        "checked": n.states.has(atspi::CHECKED),
        "selected": n.states.has(atspi::SELECTED),
        "expanded": n.states.has(atspi::EXPANDED),
    })
}

/// Whether what is inside a node is looked at too. A thing of no size may hold things that have one.
fn goes_in(states: States, rect: Rect, want: Want<'_>) -> bool {
    match want {
        Want::Named(_) => true,
        Want::Showing => {
            states.has(atspi::SHOWING)
                || (states.has(atspi::VISIBLE) && (rect.w <= 0 || rect.h <= 0))
        }
    }
}

async fn visit(c: Connection, o: Obj, coords: u32, web: bool, all: bool) -> (Node, Vec<Obj>) {
    let (role, words, states, rect) = tokio::join!(
        atspi::role_name(&c, &o),
        atspi::words(&c, &o),
        atspi::states(&c, &o),
        atspi::place(&c, &o, coords),
    );
    let rect = rect.unwrap_or_default();
    let want = if all { Want::Named("") } else { Want::Showing };
    let field = crate::values::readable(&role);
    let value = if field && (all || states.has(atspi::SHOWING)) {
        atspi::text_of(&c, &o).await
    } else {
        String::new()
    };
    let kids = if goes_in(states, rect, want) {
        atspi::children(&c, &o).await.unwrap_or_default()
    } else {
        Vec::new()
    };
    let web = web || role.starts_with("document");
    let (name, about) = words;
    let node = Node {
        role,
        name,
        about,
        states,
        rect,
        value,
        web,
    };
    (node, kids)
}

/// The nodes of a window in the tree's order.
async fn walk(bus: &Connection, top: &Obj, want: Want<'_>, coords: u32) -> Vec<Node> {
    let all = matches!(want, Want::Named(_));
    let (most, budget) = if all { FIND } else { LOOK };
    let end = Instant::now() + budget;
    let mut queue: VecDeque<(Vec<u32>, Obj, bool)> =
        VecDeque::from([(Vec::new(), top.clone(), false)]);
    let mut running = JoinSet::new();
    let mut found: Vec<(Vec<u32>, Node)> = Vec::new();
    let mut seen = 0;
    loop {
        while running.len() < AT_ONCE && seen < most {
            let Some((path, o, web)) = queue.pop_front() else {
                break;
            };
            seen += 1;
            let c = bus.clone();
            running.spawn(async move { (path, visit(c, o, coords, web, all).await) });
        }
        let left = end.saturating_duration_since(Instant::now());
        let (path, (node, kids)) = match tokio::time::timeout(left, running.join_next()).await {
            Err(_) | Ok(None) => break,
            Ok(Some(Err(_))) => continue,
            Ok(Some(Ok(done))) => done,
        };
        for (i, k) in kids.into_iter().enumerate() {
            let mut p = path.clone();
            p.push(u32::try_from(i).unwrap_or(u32::MAX));
            queue.push_back((p, k, node.web));
        }
        found.push((path, node));
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found.into_iter().map(|(_, n)| n).collect()
}

#[cfg(test)]
mod tests;
