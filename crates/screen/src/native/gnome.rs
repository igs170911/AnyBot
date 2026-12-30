//! The windows of a GNOME desktop as [`crate::gnome`] reads them, in the place of the driver's, and bringing one of
//! them to the front.

use std::time::{Duration, Instant};

use serde_json::Value;

use super::{Native, is_active};
use crate::keys::parse_combo;

/// GNOME's own key for the next window (going back, each press brings up the one that was in front longest ago, so
/// pressed again and again it comes to every window).
const NEXT_WINDOW: &str = "alt+shift+Escape";
/// How long a window is given to come up after a press, and how often that is looked at.
const COMES: Duration = Duration::from_millis(600);
const LOOK_EVERY: Duration = Duration::from_millis(40);

/// The number of the window in front, when the list says so.
fn active_id(list: &Value) -> Option<i64> {
    let all = list.get("windows")?.as_array()?;
    all.iter()
        .find(|w| is_active(w))?
        .get("window_id")?
        .as_i64()
}

impl Native {
    /// Read the windows by ourselves where the desktop is GNOME's (told when it is found: it is driven by its portal).
    #[cfg(target_os = "linux")]
    #[must_use]
    pub(crate) fn reading_gnome(mut self) -> Self {
        self.gnome = Some(crate::gnome::Gnome::default());
        self
    }

    /// The open windows of a GNOME desktop; `None` on another one.
    #[cfg(target_os = "linux")]
    pub(super) async fn gnome_windows(&self) -> Option<Value> {
        let gnome = self.gnome.as_ref()?;
        let bus = self.accessibility_bus().await?;
        let list = gnome.list(&bus).await;
        if list.is_none() {
            // the bus may be of a login that is over: the next look finds it anew
            self.a11y.lock().await.tried = false;
        }
        list
    }

    /// The elements of window `id` of a GNOME desktop: what shows of it, or what has `named` in its name.
    #[cfg(target_os = "linux")]
    pub(super) async fn gnome_elements(&self, id: i64, named: Option<&str>) -> Option<Value> {
        use crate::gnome::Want;
        let gnome = self.gnome.as_ref()?;
        let bus = self.accessibility_bus().await?;
        let want = named.map_or(Want::Showing, Want::Named);
        gnome.elements(&bus, id, want).await
    }

    /// Bring window `id` to the front with GNOME's own key; `None` on another desktop. A program there may not raise
    /// itself or another one, so the driver's way is always refused.
    pub(super) async fn raise_on_gnome(&self, id: i64) -> Option<bool> {
        let mut list = self.gnome_windows().await?;
        let input = self.input.clone()?;
        let combo = parse_combo(NEXT_WINDOW)?;
        let most = list.get("windows")?.as_array()?.len() + 1;
        let mut still = 0;
        for _ in 0..most {
            let front = active_id(&list);
            if front == Some(id) {
                return Some(true);
            }
            let i = input.clone();
            let sent = tokio::task::spawn_blocking(move || i.key(combo.mods, combo.keysym)).await;
            if !matches!(sent, Ok(Ok(()))) {
                return Some(false);
            }
            let end = Instant::now() + COMES;
            loop {
                tokio::time::sleep(LOOK_EVERY).await;
                list = self.gnome_windows().await?;
                let now = active_id(&list);
                if now.is_some() && now != front {
                    still = 0;
                    break;
                }
                if Instant::now() >= end {
                    still += 1;
                    break;
                }
            }
            // the desktop does not listen to the key (the person gave it another)
            if still >= 2 {
                return Some(false);
            }
        }
        Some(active_id(&list) == Some(id))
    }

    /// Elsewhere the driver tells the windows.
    #[cfg(not(target_os = "linux"))]
    pub(super) fn gnome_windows(&self) -> std::future::Ready<Option<Value>> {
        std::future::ready(None)
    }

    /// Elsewhere the driver reads the elements.
    #[cfg(not(target_os = "linux"))]
    pub(super) fn gnome_elements(
        &self,
        _id: i64,
        _named: Option<&str>,
    ) -> std::future::Ready<Option<Value>> {
        std::future::ready(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_window_in_front_is_the_one_said_to_be_active() {
        let list = json!({"windows": [{"window_id": 1}, {"window_id": 2, "active": true}]});
        assert_eq!(active_id(&list), Some(2));
        assert_eq!(active_id(&json!({"windows": [{"window_id": 1}]})), None);
    }
}
