//! What each Bot was given and did last: the picture and numbers it chooses from, where it clicked, which windows it
//! worked in.

use std::collections::HashMap;
use std::sync::Arc;

use super::{Screen, lock};
use crate::backend::{App, WindowInfo};
use crate::frame::Frame;
use crate::table::View;

/// The windows one Bot worked in.
#[derive(Debug, Default)]
pub(super) struct Worked {
    /// The program its last action left in front.
    acted: String,
    /// The window of each program it was seen to work in.
    windows: HashMap<String, i64>,
    /// The window it just asked for was in front already.
    there: bool,
}

impl Screen {
    /// An action of `bot` (not a look or a wait, which have no `action` here) left `program` in front.
    pub(super) fn note_acted(&self, bot: i64, args: &serde_json::Value, program: &str) {
        if args.get("action").is_some() {
            let mut worked = lock(&self.shared.worked);
            program.clone_into(&mut worked.entry(bot).or_default().acted);
        }
    }

    /// The open windows are `windows`: the one in front is the Bot's own to come back to when it acted in it.
    pub(crate) fn note_windows(&self, bot: i64, windows: &[WindowInfo]) {
        let mut worked = lock(&self.shared.worked);
        let mine = worked.entry(bot).or_default();
        if let Some(w) = windows.iter().find(|w| w.active && w.app == mine.acted) {
            mine.windows.insert(w.app.clone(), w.id);
        }
    }

    /// The window `bot` asked for is in front already: nothing is sent, so nothing changes.
    pub(crate) fn note_there(&self, bot: i64) {
        lock(&self.shared.worked).entry(bot).or_default().there = true;
    }

    /// Whether the action just done found its window in front already (asked once).
    pub(crate) fn take_there(&self, bot: i64) -> bool {
        let mut worked = lock(&self.shared.worked);
        worked
            .get_mut(&bot)
            .is_some_and(|m| std::mem::take(&mut m.there))
    }

    /// Whether `bot` worked in `window` before.
    pub(crate) fn worked_in(&self, bot: i64, window: &WindowInfo) -> bool {
        lock(&self.shared.worked)
            .get(&bot)
            .is_some_and(|m| m.windows.get(&window.app) == Some(&window.id))
    }

    /// Remember where an action clicked/dragged so the next screenshot marks the hit point.
    pub(crate) fn note_click(&self, bot: i64, at: (i32, i32)) {
        lock(&self.shared.last_click).insert(bot, at);
    }

    /// Take the last click/drag point for `bot`, if any.
    pub(crate) fn take_click(&self, bot: i64) -> Option<(i32, i32)> {
        lock(&self.shared.last_click).remove(&bot)
    }

    /// Record the actual screen-to-picture scale of the image sent to `bot`.
    pub(crate) fn set_shown_scale(&self, bot: i64, scale: f64) {
        if scale > 0.0 {
            lock(&self.shared.shown_scale).insert(bot, scale);
        }
    }

    /// `bot` was given this picture: its coordinates are judged against it.
    pub(crate) fn note_given(&self, bot: i64, frame: &Frame) {
        lock(&self.shared.given).insert(bot, Arc::new(frame.clone()));
    }

    /// The picture `bot` was last given.
    pub(crate) fn given(&self, bot: i64) -> Option<Arc<Frame>> {
        lock(&self.shared.given).get(&bot).cloned()
    }

    /// Actual screen-to-picture scale of the last image sent to `bot`.
    pub(crate) fn shown_scale(&self, bot: i64) -> Option<f64> {
        lock(&self.shared.shown_scale).get(&bot).copied()
    }

    /// The numbered elements this Bot was last given.
    pub(crate) fn numbers(&self, bot: i64) -> View {
        lock(&self.shared.tables)
            .get(&bot)
            .map(|t| t.view().clone())
            .unwrap_or_default()
    }

    /// The Bots whose last action failed.
    pub(crate) fn failures(&self) -> &crate::careful::Failures {
        &self.shared.failures
    }

    /// Whether `bot` was not yet told in `turn` that no window can be read here; from now on it was.
    pub(crate) fn first_told(&self, bot: i64, turn: i64) -> bool {
        lock(&self.shared.told_unreadable).insert(bot, turn) != Some(turn)
    }

    /// The program that was in front when this Bot last looked.
    pub(crate) fn last_front(&self, bot: i64) -> Option<App> {
        lock(&self.shared.tables)
            .get(&bot)
            .and_then(|t| t.front().cloned())
    }
}
