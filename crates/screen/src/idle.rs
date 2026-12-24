//! Actions that did nothing (M6-polish.3b): which actions should show a change on the screen, and when the same action
//! is the one that just had no effect. The Bot is told so, and a repeat is not sent while the screen has not moved.

use serde_json::{Map, Value};

use crate::act::text;
use crate::frame::Frame;

/// How far apart two points of the same click may be (in the pixels the Bot sees) and still be the same place.
const NEAR: i64 = 8;

/// The fields of a point: compared with a margin, not for equality.
const POINTS: &[&str] = &["x", "y", "to_x", "to_y"];

/// Whether `args` is an action that should change what the screen shows, so that no change means it did not work: a
/// click (a double or right click too), text typed, the wheel, an opened program. Keys are never judged: shortcuts that
/// show nothing are too many to list (save, copy, volume, input method, undo with nothing to undo, backspace in an
/// empty field), and a wrong guess stops a batch or holds back a second press that was meant. Hover, long press, drag,
/// the menu and waiting may leave the screen as it was on purpose too.
pub(crate) fn judged(args: &Value) -> bool {
    matches!(
        text(args, "action"),
        Some("click" | "type" | "scroll" | "open_app")
    )
}

/// Whether what `args` does may take a while to show: a click asks a server, a program starts. Typing and the wheel
/// show at once or not at all.
pub(crate) fn may_be_late(args: &Value) -> bool {
    matches!(text(args, "action"), Some("click" | "open_app"))
}

/// Whether a batch stops at a step of this action that changed nothing: not the wheel, since "scroll to the end, then
/// go on" is how a page is worked through, and it says so only as information.
pub(crate) fn stops_batch(args: &Value) -> bool {
    judged(args) && text(args, "action") != Some("scroll")
}

/// One action as it was asked for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sig {
    rest: Map<String, Value>,
    points: Vec<(&'static str, i64)>,
}

impl Sig {
    pub(crate) fn of(args: &Value) -> Self {
        let mut rest = args.as_object().cloned().unwrap_or_default();
        // only what is done counts: what a batch step expects afterwards does not
        rest.remove("expect");
        let points = POINTS
            .iter()
            .filter_map(|k| rest.remove(*k).and_then(|v| v.as_i64()).map(|v| (*k, v)))
            .collect();
        Self { rest, points }
    }

    /// The same action: the same words and numbers, and the points of it no more than `NEAR` apart.
    pub(crate) fn same(&self, other: &Self) -> bool {
        self.rest == other.rest
            && self.points.len() == other.points.len()
            && self
                .points
                .iter()
                .zip(&other.points)
                .all(|(a, b)| a.0 == b.0 && (a.1 - b.1).abs() <= NEAR)
    }
}

/// The action that last did nothing, and the screen it left.
#[derive(Debug, Clone)]
pub(crate) struct Idle {
    pub sig: Sig,
    pub frame: std::sync::Arc<Frame>,
}

#[cfg(test)]
mod tests;
