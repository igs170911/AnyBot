//! Whether words of the Bot may stand in a box while nothing can be read (INV-post-3). Stricter than what
//! [`super::Whole`] keeps for a box that is read back: only what surely takes them away counts as gone.

use crate::keys::{ALT, CTRL, Combo, SUPER};

const BACK_SPACE: u32 = 0xff08;
const TAB: u32 = 0xff09;
const RETURN: u32 = 0xff0d;
const ESCAPE: u32 = 0xff1b;
const LEFT: u32 = 0xff51;
const RIGHT: u32 = 0xff53;
const F5: u32 = 0xffc2;
const DELETE: u32 = 0xffff;

/// How an input may send what stands in a box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    /// A click anywhere, which may be on the send button.
    Press,
    /// Enter or space, which press the button that has the focus.
    Enter,
    /// ctrl+Enter, or a line end after typed text: the send key of most boxes.
    Send,
    /// Line ends inside typed text: what follows one goes wherever the focus is then.
    Lines,
}

impl Way {
    /// The way `combo` may send, if it may.
    pub(crate) fn of_key(combo: &str) -> Option<Self> {
        let c = crate::keys::parse_combo(combo)?;
        match c.keysym {
            RETURN if c.mods & (CTRL | SUPER) != 0 => Some(Self::Send),
            RETURN => Some(Self::Enter),
            0x20 if c.mods == 0 => Some(Self::Enter),
            _ => None,
        }
    }

    /// The way typing `text` may send, if it may.
    pub(crate) fn of_text(text: &str) -> Option<Self> {
        let ends = ['\n', '\r'];
        if text.trim_end_matches(ends).contains(ends) {
            return Some(Self::Lines);
        }
        text.ends_with(ends).then_some(Self::Send)
    }
}

/// Where the Bot's words may be.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Unread {
    /// Words were put into the page, and nothing since surely took them or the page away.
    draft: bool,
    /// The focus is in the browser's own box; whether Enter there leaves the page.
    bar: Option<bool>,
    /// Everything in the box is selected.
    selected: bool,
}

impl Unread {
    pub(super) fn may_send(self, way: Way) -> bool {
        match way {
            Way::Press => self.draft,
            Way::Enter => self.draft && self.bar.is_none(),
            Way::Send => self.bar.is_none(),
            Way::Lines => true,
        }
    }

    /// Something was clicked: `bar` when it is known to be an address bar or a search box.
    pub(super) fn clicked(&mut self, bar: bool) {
        self.bar = bar.then_some(false);
        self.selected = false;
    }

    /// Text went into whatever has the focus.
    pub(super) fn put(&mut self, text: &str) {
        self.selected = false;
        if self.bar.is_none() {
            self.draft = true;
        } else if text.ends_with(['\n', '\r']) {
            self.entered();
        }
    }

    fn entered(&mut self) {
        if self.bar.take() == Some(true) {
            self.draft = false;
        }
    }

    pub(super) fn pressed(&mut self, c: Combo) {
        let ctrl = c.mods & (CTRL | SUPER) != 0;
        let is = |letter: char| ctrl && c.keysym == u32::from(letter);
        let selected = std::mem::replace(&mut self.selected, is('a'));
        let left = matches!(c.keysym, LEFT | RIGHT) && c.mods & ALT != 0;
        if is('l') {
            self.bar = Some(true);
        } else if ['t', 'n', 'k', 'f'].into_iter().any(is) {
            // another tab or a search: the page and the words on it stay
            self.bar = Some(false);
        } else if c.keysym == RETURN {
            self.entered();
        } else if matches!(c.keysym, ESCAPE | TAB) {
            self.bar = None;
        } else if left || c.keysym == F5 || is('r') {
            *self = Self::default();
        } else if selected
            && self.bar.is_none()
            && (matches!(c.keysym, BACK_SPACE | DELETE) || is('x'))
        {
            self.draft = false;
        }
    }
}

#[cfg(test)]
mod tests;
