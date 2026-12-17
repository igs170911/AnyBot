//! Actions that did nothing (M6-polish.3b): which actions should show a change on the screen, and when the same action
//! is the one that just had no effect. The Bot is told so, and a repeat is not sent while the screen has not moved.

use serde_json::{Map, Value};

use crate::act::text;
use crate::frame::Frame;

/// How far apart two points of the same click may be (in the pixels the Bot sees) and still be the same place.
const NEAR: i64 = 8;

/// The fields of a point: compared with a margin, not for equality.
const POINTS: &[&str] = &["x", "y", "to_x", "to_y"];

/// Keys that can do something without the screen showing it: moving the cursor or the focus, copying, selecting,
/// closing what is not open, holding a modifier. Never judged by what the screen did.
const QUIET_KEYS: &[&str] = &[
    "tab", "escape", "esc", "up", "down", "left", "right", "home", "end", "shift", "ctrl",
    "control", "alt", "meta", "super", "cmd", "command", "win", "windows",
];

/// Whether `args` is an action that should change what the screen shows, so that no change means it did not work: a
/// click, text typed, most keys, the wheel, an opened program. Hover, long press, drag, the menu and waiting may leave
/// the screen as it was on purpose, and so may the keys of `QUIET_KEYS` and copy or select-all: they are not judged.
pub(crate) fn judged(args: &Value) -> bool {
    match text(args, "action") {
        Some("click" | "type" | "scroll" | "open_app") => true,
        Some("key") => text(args, "key").is_some_and(visible_key),
        _ => false,
    }
}

fn visible_key(combo: &str) -> bool {
    let low = combo.to_lowercase();
    let parts: Vec<&str> = low.split('+').map(str::trim).collect();
    let Some(last) = parts.last() else {
        return false;
    };
    let command = parts
        .iter()
        .any(|p| matches!(*p, "ctrl" | "control" | "cmd" | "command"));
    !(QUIET_KEYS.contains(last) || (command && matches!(*last, "c" | "a" | "insert")))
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
