//! GNOME's own "stop sharing the screen" button in its top bar: it is there because AnyBot is connected, and a press on
//! it sent by AnyBot cuts that very connection, so such a press is not sent (INV-live-13). A press with the computer's
//! own mouse does not come this way and still ends the sharing.

use std::collections::VecDeque;
use std::time::Duration;

use zbus::Connection;

use super::Op;
use crate::atspi::{self, Obj};

/// The height the top bar is looked for in, in the desktop's own coordinates: below it nothing is asked.
const BAR: i32 = 48;
/// The longest the look may take; a press it cannot tell about is sent.
const BUDGET: Duration = Duration::from_millis(400);
/// The most things looked at.
const MAX_NODES: usize = 600;
/// Roles of the accessibility tree: a push button, and words.
const BUTTON: u32 = 43;
const LABEL: u32 = 29;

/// Where the first press of a batch lands, on the stream.
pub(super) fn pressed_at(ops: &[Op]) -> Option<(f64, f64)> {
    let mut at = None;
    for op in ops {
        match *op {
            Op::Move(x, y) => at = Some((x, y)),
            Op::Button(_, true) => return at,
            _ => {}
        }
    }
    None
}

/// Whether what is at a point of the desktop is that button. `session` is the user's session bus.
pub(super) async fn is_stop(session: &Connection, at: (i32, i32)) -> bool {
    if !(0..BAR).contains(&at.1) {
        return false;
    }
    let look = async {
        let bus = atspi::bus_on(session).await?;
        on_stop(&bus, at).await
    };
    let found = tokio::time::timeout(BUDGET, look).await;
    found.ok().flatten().unwrap_or(false)
}

async fn on_stop(bus: &Connection, at: (i32, i32)) -> Option<bool> {
    let mut shell = None;
    for app in atspi::children(bus, &atspi::registry()?).await? {
        if atspi::name(bus, &app).await.as_deref() == Some("gnome-shell") {
            shell = Some(app);
            break;
        }
    }
    let mut queue: VecDeque<(Obj, usize)> = VecDeque::from([(shell?, 0)]);
    let mut seen = 0;
    while let Some((o, depth)) = queue.pop_front() {
        seen += 1;
        if seen > MAX_NODES {
            return None;
        }
        // the program, its stage and the group on it do not say where they are
        if depth > 2 && !atspi::holds(bus, &o, at).await {
            continue;
        }
        if atspi::role(bus, &o).await == Some(BUTTON) && two_pictures(bus, &o).await {
            return Some(true);
        }
        let kids = atspi::children(bus, &o).await.unwrap_or_default();
        queue.extend(kids.into_iter().map(|k| (k, depth + 1)));
    }
    Some(false)
}

/// The button is told by its look, whatever language the desktop is in: a box with two pictures and no words. (The one
/// that stops a screen recording has the time beside its picture; the other things of the bar are menus.)
async fn two_pictures(bus: &Connection, button: &Obj) -> bool {
    let Some(boxes) = atspi::children(bus, button).await else {
        return false;
    };
    let [only] = boxes.as_slice() else {
        return false;
    };
    let pictures = atspi::children(bus, only).await.unwrap_or_default();
    if pictures.len() != 2 {
        return false;
    }
    for p in &pictures {
        if atspi::role(bus, p).await.is_none_or(|r| r == LABEL) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests;
