//! Asking the window manager to close a window, as its × does: nothing comes to the front and no key is pressed.

use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, Window,
};

use super::X11;

/// Who asks: a tool the person uses, not a program for itself (the source indication of EWMH).
const PAGER: u32 = 2;

impl X11 {
    /// Ask for window `id` to be closed; `None` when this desktop's window manager does not take such a request.
    pub(super) fn ask_to_close(&self, id: i64) -> Option<()> {
        let window = Window::try_from(id).ok()?;
        let close = self.atom("_NET_CLOSE_WINDOW")?;
        let taken = self.property(self.root, "_NET_SUPPORTED", AtomEnum::ATOM)?;
        if !taken.as_chunks::<4>().0.contains(&close.to_ne_bytes()) {
            return None;
        }
        let ask = ClientMessageEvent::new(32, window, close, [0, PAGER, 0, 0, 0]);
        let to = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        self.conn
            .send_event(false, self.root, to, ask)
            .ok()?
            .check()
            .ok()?;
        self.conn.flush().ok()
    }
}
