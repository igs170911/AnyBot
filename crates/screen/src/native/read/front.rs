//! Where the window in front is on the screen.

use super::windows_of;
use crate::backend::{App, Rect};
use crate::native::{Native, pick_window};

impl Native {
    /// The rectangle of the window of `front` in the driver's list; `None` when the list has no such window.
    pub(crate) async fn window_rect(&self, front: &App) -> Option<Rect> {
        let listed = self.windows().await.ok()?;
        let (pid, id) = pick_window(&listed, front)?;
        windows_of(&listed)
            .into_iter()
            .find(|w| (w.pid, w.id) == (pid, id))
            .map(|w| w.rect)
    }
}
