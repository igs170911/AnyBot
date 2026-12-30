//! The open windows, bringing one to the front, and what the window in front holds out of sight.

use serde_json::{Value, json};

use super::{Native, pick_window};
use crate::backend::{Beyond, Rect, Result, WindowInfo};

/// The most windows told.
const MOST: usize = 24;

/// Whether the driver says this element is scrolled out of the part of its page that shows (it gives the place it
/// would be at, which can be over the browser's toolbar or outside a small list's box).
pub(super) fn out_of_sight(element: &Value) -> bool {
    element
        .get("description")
        .and_then(Value::as_str)
        .is_some_and(|d| d.starts_with("off-screen"))
}

/// The windows of the driver's list with a program and a title: the ones on the screen from the front back, then the
/// ones put away.
pub(super) fn listed(list: &Value, front: Option<(i64, i64)>) -> Vec<WindowInfo> {
    let Some(all) = list.get("windows").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out: Vec<(bool, i64, WindowInfo)> = all
        .iter()
        .filter_map(|w| {
            let text = |k: &str| w.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
            let away = w.get("is_on_screen").and_then(Value::as_bool) == Some(false);
            let (pid, id) = (w.get("pid")?.as_i64()?, w.get("window_id")?.as_i64()?);
            let info = WindowInfo {
                app: text("app_name"),
                title: text("title"),
                active: front == Some((pid, id)),
                pid,
                id,
                away,
            };
            let z = w.get("z_index").and_then(Value::as_i64).unwrap_or(-1);
            // a program's hidden helpers have no title; a real window put away does
            let real = !info.title.is_empty() || (!away && !info.app.is_empty());
            real.then_some((away, -z, info))
        })
        .collect();
    out.sort_by_key(|(away, z, w)| (*away, !w.active, *z));
    out.into_iter().map(|(_, _, w)| w).take(MOST).collect()
}

/// The elements of a driver's answer whose text holds `name` and that are out of sight.
pub(super) fn beyond_in(state: &Value, window: Rect, name: &str) -> Vec<Beyond> {
    let want = name.trim().to_lowercase();
    let Some(list) = state.get("elements").and_then(Value::as_array) else {
        return Vec::new();
    };
    list.iter()
        .filter(|e| out_of_sight(e))
        .filter_map(|e| {
            let label = e.get("label").and_then(Value::as_str)?;
            let f = e.get("frame")?;
            let rect = Rect {
                x: super::elements::int(f, "x"),
                y: super::elements::int(f, "y"),
                w: super::elements::int(f, "w"),
                h: super::elements::int(f, "h"),
            };
            let named = !want.is_empty() && label.to_lowercase().contains(&want);
            (named && rect.w > 0 && rect.h > 0).then(|| Beyond {
                name: label.to_owned(),
                rect,
                window,
            })
        })
        .collect()
}

impl Native {
    pub(super) async fn open_windows(&self) -> Vec<WindowInfo> {
        let Ok(list) = self.windows().await else {
            return Vec::new();
        };
        let front = self.front_app().await.ok();
        listed(&list, front.and_then(|f| pick_window(&list, &f)))
    }

    /// Bring the window to the front; a desktop that does not let that be done says `false`.
    pub(super) async fn raise_window(&self, pid: i64, id: i64) -> Result<bool> {
        let raised = match self.raise_on_gnome(id).await {
            Some(up) => up,
            None => {
                let args = json!({"pid": pid, "window_id": id});
                self.cua.call("bring_to_front", args).await.is_ok()
            }
        };
        if raised {
            // the compositor may take the pointer along: nothing is known of where it is
            *super::lock(&self.left_at) = None;
        }
        Ok(raised)
    }

    /// Ask the desktop to close the window; `false` where our own input has no way to ask.
    pub(super) async fn close_window(&self, id: i64) -> Result<bool> {
        let Some(input) = self.input.clone() else {
            return Ok(false);
        };
        tokio::task::spawn_blocking(move || input.close_window(id))
            .await
            .map_err(super::failed)
    }

    pub(super) async fn beyond_named(&self, name: &str) -> Vec<Beyond> {
        match self.tree_with(name).await {
            Some((state, _, top)) => beyond_in(&state, top.rect, name),
            None => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
