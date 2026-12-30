//! The pages a Bot opens in the person's own browser: a browser keeps every page in memory, and nobody closed them.
//! A Bot's pages go into windows of its own, never as tabs among the person's, so a whole window can be closed without
//! touching a tab of theirs. It is closed when the turn is over, or earlier when the turn opens many; a page the
//! person is to have (`keep`) and one with something unsaved in it stay (INV-screen-11).

use std::sync::{Mutex, MutexGuard, PoisonError};

use anybot_tools::ToolContext;

use crate::backend::WindowInfo;
use crate::native_act::is_browser;

mod open;
mod shut;
pub(crate) use open::{claim, plan, show};

/// How many pages are opened in one window before another is started.
const PAGES_EACH: u32 = 3;
/// How many windows one turn has at most: the oldest is closed before another is opened. So a turn has at most six
/// pages (as the `browser` tool's own limit is), and the last four are always there.
const WINDOWS_EACH: usize = 2;

/// A browser window that is a Bot's own.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Own {
    id: i64,
    bot: i64,
    thread: i64,
    turn: i64,
    /// How many pages were opened in it.
    pages: u32,
    /// What it was open for is done: it is to be closed.
    over: bool,
}

impl Own {
    fn of(&self, ctx: &ToolContext) -> bool {
        (self.bot, self.thread, self.turn) == (ctx.bot_id, ctx.thread_id, ctx.turn_id)
    }
}

/// The browser windows on one screen that are the Bots' own.
#[derive(Default)]
pub(crate) struct Pages {
    list: Mutex<Vec<Own>>,
    /// Held while an action or a closing sends its input: a window is not closed in the middle of another Bot's step.
    pub(crate) hands: tokio::sync::Mutex<()>,
}

impl Pages {
    fn list(&self) -> MutexGuard<'_, Vec<Own>> {
        self.list.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Window `id` was opened for this turn, with one page.
    fn add(&self, ctx: &ToolContext, id: i64) {
        self.list().push(Own {
            id,
            bot: ctx.bot_id,
            thread: ctx.thread_id,
            turn: ctx.turn_id,
            pages: 1,
            over: false,
        });
    }

    /// One more page was opened in window `id`.
    fn another_page(&self, id: i64) {
        if let Some(o) = self.list().iter_mut().find(|o| o.id == id) {
            o.pages += 1;
        }
    }

    /// The Bot goes back to window `id`: when it is its own it is this turn's from now on, and the person's when it is
    /// to be kept.
    pub(crate) fn taken_up(&self, ctx: &ToolContext, id: i64, keep: bool) {
        let mut list = self.list();
        if keep {
            list.retain(|o| o.id != id);
        } else if let Some(o) = list.iter_mut().find(|o| o.id == id) {
            o.bot = ctx.bot_id;
            o.thread = ctx.thread_id;
            o.turn = ctx.turn_id;
            o.over = false;
        }
    }

    /// The window among those `open` where this turn's next page goes: the last one it opened, while there is room.
    fn room<'a>(&self, ctx: &ToolContext, open: &'a [WindowInfo]) -> Option<&'a WindowInfo> {
        let list = self.list();
        let last = list.iter().rev().find(|o| o.of(ctx) && !o.over)?;
        let there = open.iter().find(|w| w.id == last.id)?;
        (last.pages < PAGES_EACH).then_some(there)
    }

    /// Before this turn opens another window: its oldest one when it has as many as it may, and whatever is left of
    /// the conversation's earlier turns (a hand that was offline did not hear of their end), are to be closed.
    fn make_room(&self, ctx: &ToolContext) {
        let mut list = self.list();
        for o in list.iter_mut() {
            o.over |= o.bot == ctx.bot_id && o.thread == ctx.thread_id && o.turn != ctx.turn_id;
        }
        let mine: Vec<i64> = list
            .iter()
            .filter(|o| o.of(ctx) && !o.over)
            .map(|o| o.id)
            .collect();
        let many = (mine.len() + 1).saturating_sub(WINDOWS_EACH);
        for o in list.iter_mut().filter(|o| mine[..many].contains(&o.id)) {
            o.over = true;
        }
    }

    /// The turn is over: its windows are to be closed.
    fn end(&self, thread: i64, turn: i64) {
        for o in self.list().iter_mut() {
            o.over |= (o.thread, o.turn) == (thread, turn);
        }
    }

    /// The windows to be closed, and whose they are.
    fn over(&self) -> Vec<(i64, i64)> {
        let list = self.list();
        list.iter()
            .filter(|o| o.over)
            .map(|o| (o.id, o.bot))
            .collect()
    }

    /// Whether window `id` is still to be closed (the Bot may have gone back to it meanwhile).
    fn still_over(&self, id: i64) -> bool {
        self.list().iter().any(|o| o.id == id && o.over)
    }

    fn forget(&self, id: i64) {
        self.list().retain(|o| o.id != id);
    }
}

/// Whether `name`, as the Bot calls a program, means a web browser.
pub(crate) fn means_browser(name: &str) -> bool {
    is_browser(name)
        || crate::words::GENERIC_APPS
            .iter()
            .any(|(word, kind)| *kind == "webbrowser" && name.contains(word))
}

#[cfg(test)]
mod tests;
