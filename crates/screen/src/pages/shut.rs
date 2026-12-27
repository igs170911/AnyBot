//! Closing the windows that were a Bot's own.

use std::time::{Duration, Instant};

use crate::act::raise;
use crate::backend::{Act, WindowInfo};
use crate::screen::Screen;

/// How long a window is given to close.
const CLOSES: Duration = Duration::from_secs(2);
const LOOK_EVERY: Duration = Duration::from_millis(100);
/// A window that could not be closed (the person was using the computer all along) is tried again after this long.
const AGAIN: Duration = Duration::from_secs(5);
/// How often it is tried; each try waits up to a minute for the person to be still.
const TRIES: u32 = 30;
/// Closes the window in front with all its tabs, in every browser.
const CLOSE_WINDOW: &str = if cfg!(target_os = "macos") {
    "cmd+shift+w"
} else {
    "ctrl+shift+w"
};

/// What became of a window that was to close.
#[derive(Debug, PartialEq, Eq)]
enum Shut {
    Gone,
    /// A page asks whether to leave what was written in it: it stays, for the person.
    Unsaved,
    /// It could not be asked to close now.
    Later,
}

impl Screen {
    /// Turn `turn` of conversation `thread` is over: the browser windows it opened are closed, here and on the Bots'
    /// own desktops, but for those the person was to have (INV-screen-11).
    pub async fn end_turn(&self, thread: i64, turn: i64) {
        self.pages().end(thread, turn);
        self.shut_when_free().await;
        if let Some(desks) = &self.desks {
            for screen in desks.screens().await {
                screen.pages().end(thread, turn);
                screen.shut_when_free().await;
            }
        }
    }

    async fn shut_when_free(&self) {
        for _ in 0..TRIES {
            if self.pages().over().is_empty() {
                return;
            }
            // the person at the desk goes first: a window may have to come to the front to be closed
            if self.make_way().await.is_ok() {
                let _hands = self.pages().hands.lock().await;
                self.shut_over().await;
            }
            if self.pages().over().is_empty() {
                return;
            }
            tokio::time::sleep(self.paced(100, AGAIN)).await;
        }
    }

    /// Close the windows that are to be closed; whether there were any.
    pub(super) async fn shut_over(&self) -> bool {
        let over = self.pages().over();
        for (id, bot) in &over {
            if self.pages().still_over(*id) && self.shut(*id, *bot).await != Shut::Later {
                self.pages().forget(*id);
            }
        }
        !over.is_empty()
    }

    async fn window(&self, id: i64) -> Option<WindowInfo> {
        let open = self.backend.windows().await;
        open.into_iter().find(|w| w.id == id)
    }

    /// Bring window `id` to the front and press `combo` in it, and in no other.
    async fn press_in(&self, id: i64, bot: i64, combo: &str) -> bool {
        let Some(w) = self.window(id).await else {
            return false;
        };
        let up = raise(self, bot, &w).await == Ok(true);
        self.take_there(bot);
        if !up || !self.window(id).await.is_some_and(|w| w.active) {
            return false;
        }
        let combo = combo.to_owned();
        self.backend.act(Act::Key { combo }).await.is_ok()
    }

    async fn shut(&self, id: i64, bot: i64) -> Shut {
        let Some(w) = self.window(id).await else {
            return Shut::Gone;
        };
        // where the desktop closes a window by itself nothing comes to the front
        let asked =
            self.backend.close(&w).await == Ok(true) || self.press_in(id, bot, CLOSE_WINDOW).await;
        if !asked {
            return Shut::Later;
        }
        let end = Instant::now() + self.paced(25, CLOSES);
        loop {
            if self.window(id).await.is_none() {
                return Shut::Gone;
            }
            if Instant::now() >= end {
                break;
            }
            tokio::time::sleep(LOOK_EVERY).await;
        }
        // 「Leave site?」 is answered with no
        self.press_in(id, bot, "Escape").await;
        Shut::Unsaved
    }
}

#[cfg(test)]
mod tests;
