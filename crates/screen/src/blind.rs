//! A window in front that nothing can be read of (a program that tells no elements, or the desktop's accessibility
//! service is not there): which picture of it a look gave (INV-screen-16), and what may not be done in a browser then
//! (INV-post-3).

use std::collections::VecDeque;

use anybot_tools::{ToolContext, ToolOutput};

use crate::backend::Shot;
use crate::frame::Frame;
use crate::post_words as pw;
use crate::posting::whole::Way;
use crate::screen::{Screen, Seen};

/// So many different pictures are kept to be known again: a Bot that goes back and forth between a few is seen to.
const KEPT: usize = 4;
/// The pictures are compared this many times smaller: what [`Frame::nearly`] lets pass for a text cursor is then as big
/// as a clock whose minute changed, and they take little memory.
const SMALLER: u32 = 4;

/// Whether nothing was read of the window in front.
pub(crate) fn unread(shot: &Shot) -> bool {
    !shot.elements.iter().any(|e| e.app == shot.front.program)
}

/// The last pictures of windows nothing could be read of, each with its number.
#[derive(Debug, Default)]
pub(crate) struct Pictures {
    last: u32,
    kept: VecDeque<(u32, Frame)>,
}

impl Pictures {
    /// The number of `frame`: the one it had when it was seen a moment ago (a blinking cursor or a clock makes no
    /// other picture), else a new one.
    pub(crate) fn number(&mut self, frame: &Frame) -> u32 {
        let small = frame.resized(frame.w / SMALLER, frame.h / SMALLER);
        let known = self.kept.iter().position(|(_, k)| k.nearly(&small));
        let one = known.and_then(|i| self.kept.remove(i)).unwrap_or_else(|| {
            self.last += 1;
            (self.last, small)
        });
        let n = one.0;
        self.kept.push_front(one);
        self.kept.truncate(KEPT);
        n
    }

    /// The window can be read again: its pictures are not needed.
    pub(crate) fn forget(&mut self) {
        self.kept.clear();
    }
}

/// Refuse what may send words (`way`) from a browser nothing can be read of: nobody can tell whether they are whole. A
/// window whose program is not known either may be one.
pub(crate) async fn refuse(
    s: &Screen,
    ctx: &ToolContext,
    seen: &Seen,
    way: Way,
) -> Result<(), String> {
    let program = &seen.shot.front.program;
    let browser = program.is_empty() || crate::native_act::is_browser(program);
    if !browser || !unread(&seen.shot) || !s.posting().whole.may_send(ctx.bot_id, way) {
        return Ok(());
    }
    Err(pw::unread_send(s.backend.unreadable().await))
}

/// Say, once a turn, that it is the desktop's accessibility service that is missing, not the elements of one window.
pub(crate) async fn tell_once(s: &Screen, ctx: &ToolContext, out: &mut ToolOutput) {
    if s.numbers(ctx.bot_id).0.is_empty()
        && s.backend.unreadable().await
        && s.first_told(ctx.bot_id, ctx.turn_id)
    {
        out.text = format!("{}\n{}", pw::NO_ACCESSIBILITY, out.text);
    }
}

#[cfg(test)]
mod tests;
