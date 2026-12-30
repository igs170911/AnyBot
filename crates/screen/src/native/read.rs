//! Reading the elements of every window on the screen (#698): the windows the driver lists on the screen, the one in
//! front read with the whole budget and a few others with a small one, put together by [`crate::gather`]; on Linux
//! the fields' text comes from the accessibility tree.

use serde_json::{Value, json};

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use super::{Native, elements_of, lock, pick_window};
use crate::backend::{App, Element, Rect};
use crate::cua::Cua;
use crate::frame::Frame;
use crate::gather::{Read, Window, gather, piles, unpiled};

/// The most elements one read of the window in front walks, and the most milliseconds it may take.
const WALK_ELEMENTS: u32 = 400;
const WALK_MS: u32 = 3000;
/// The windows behind it: how many are read, and a smaller budget each, so a look does not take much longer.
const OTHERS: usize = 3;
const OTHER_ELEMENTS: u32 = 120;
const OTHER_MS: u32 = 800;
/// Looking for one name walks the whole tree of the window in front, up to this many nodes and milliseconds.
const FIND_ELEMENTS: u32 = 6000;
const FIND_MS: u32 = 4000;
/// A window behind that gave no elements is not read again for this long (each read of one costs half a second).
const BARREN: std::time::Duration = std::time::Duration::from_secs(60);

/// What was read of the windows on the screen, to use a window behind the one in front again while its part of the
/// screen shows the same pixels (the same check, `Frame::nearly_in`, that keeps a whole look, and for as long).
#[derive(Default)]
pub(crate) struct Behind {
    /// The picture the windows were read with, and when.
    seen: Option<(Frame, Instant)>,
    windows: HashMap<i64, (Rect, Vec<Element>)>,
    /// Windows that gave no elements (a terminal), and when.
    barren: HashMap<i64, Instant>,
    /// The spots a window's program piled its elements up on, when it was read last.
    piled: HashMap<i64, HashSet<(i32, i32)>>,
}

impl Behind {
    /// The elements read last of `w`, while it is where it was and the part of it that `cover` (the window in front)
    /// leaves showing has (nearly) the pixels it had then: what goes on under the window in front says nothing here.
    pub(crate) fn kept(&self, w: &Window, now: &Frame, cover: Rect) -> Option<Vec<Element>> {
        let (then, at) = self.seen.as_ref()?;
        let (rect, list) = self.windows.get(&w.id)?;
        let fresh = at.elapsed() < crate::screen::SEEN_FOR;
        let same = || {
            super::visible::parts(w.rect, cover)
                .into_iter()
                .all(|p| then.nearly_in(now, Some(p)))
        };
        (fresh && *rect == w.rect && same()).then(|| list.clone())
    }

    /// Whether `w` gave nothing a short while ago.
    pub(crate) fn barren(&self, w: &Window) -> bool {
        self.barren.get(&w.id).is_some_and(|t| t.elapsed() < BARREN)
    }

    /// Remember the windows of the look made with `now` (what was read and what was used again).
    pub(crate) fn remember(&mut self, now: Frame, reads: &[Read]) {
        self.seen = Some((now, Instant::now()));
        self.windows = reads
            .iter()
            .map(|r| (r.window.id, (r.window.rect, r.elements.clone())))
            .collect();
    }

    /// `w` was read and gave nothing.
    pub(crate) fn found_barren(&mut self, w: &Window) {
        self.barren.insert(w.id, Instant::now());
    }
}

/// An element that runs past the edge of its window (a button half under the bottom of a small window) is pressed in
/// the part that shows: its middle would be on the window's border or on the next window. One wholly outside (a
/// menu that opens past the window) is left as the driver gave it.
pub(crate) fn clip(list: &mut [Element], window: Rect) {
    if window.w <= 0 || window.h <= 0 {
        return;
    }
    for e in list {
        if let Some(seen) = e.rect.within(&window) {
            e.rect = seen;
        }
    }
}

/// Whether a read stopped before it got to the end of what the window shows of a web page: the driver walks a page from
/// its top, so on one scrolled down a long way all it walked is above, and what is in sight was never reached.
pub(crate) fn cut_short(state: &Value, window: Rect) -> bool {
    let web = || {
        let all = state.get("elements").and_then(Value::as_array);
        all.into_iter()
            .flatten()
            .filter(|e| e.get("in_web_content").and_then(Value::as_bool) == Some(true))
            .filter_map(|e| e.get("frame"))
    };
    state.get("truncated").and_then(Value::as_bool) == Some(true)
        && web().next().is_some()
        && !web().any(|f| int(f, "y") >= window.y + window.h)
}

/// The part of a window that is on a screen of this size (all of it when none is).
fn showing(window: Rect, (w, h): (i32, i32)) -> Rect {
    window.within(&Rect { x: 0, y: 0, w, h }).unwrap_or(window)
}

/// What to do with one window behind the one in front.
enum Plan {
    Read,
    Kept(Vec<Element>),
    Skip,
}

fn int(v: &Value, key: &str) -> i32 {
    v.get(key)
        .and_then(Value::as_f64)
        .map_or(0, |f| f.round() as i32)
}

/// The windows of the driver's list that are on the screen, with a size and a program.
pub(crate) fn windows_of(list: &Value) -> Vec<Window> {
    let Some(all) = list.get("windows").and_then(Value::as_array) else {
        return Vec::new();
    };
    all.iter()
        .filter(|w| w.get("is_on_screen").and_then(Value::as_bool) != Some(false))
        .filter_map(|w| {
            let b = w.get("bounds").unwrap_or(w);
            let text = |k: &str| w.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
            let rect = Rect {
                x: int(b, "x"),
                y: int(b, "y"),
                w: int(b, if b.get("w").is_some() { "w" } else { "width" }),
                h: int(b, if b.get("h").is_some() { "h" } else { "height" }),
            };
            Some(Window {
                pid: w.get("pid")?.as_i64()?,
                id: w.get("window_id")?.as_i64()?,
                app: text("app_name"),
                title: text("title"),
                rect,
                z: w.get("z_index").and_then(Value::as_i64),
            })
            .filter(|w| w.rect.w > 0 && w.rect.h > 0)
        })
        .collect()
}

/// The window `front` and the others from the front back (a known z order first), or nothing when no window is in front.
pub(crate) fn stacking(windows: Vec<Window>, front: (i64, i64)) -> Vec<Window> {
    let Some(i) = windows.iter().position(|w| (w.pid, w.id) == front) else {
        return Vec::new();
    };
    let mut rest = windows;
    let top = rest.remove(i);
    rest.sort_by_key(|w| std::cmp::Reverse(w.z));
    std::iter::once(top).chain(rest).collect()
}

/// The name the accessibility tree gives the window: its frame's, else its title.
fn frame_name(state: &Value, title: &str) -> String {
    state
        .get("elements")
        .and_then(Value::as_array)
        .and_then(|l| {
            l.iter()
                .find(|e| e.get("role").and_then(Value::as_str) == Some("frame"))
        })
        .and_then(|e| e.get("label").and_then(Value::as_str))
        .filter(|l| !l.is_empty())
        .unwrap_or(title)
        .to_owned()
}

/// The elements of a driver's answer for `window` whose text holds `name` (it gives their holders too), keyed and cut to
/// the window as a look does.
pub(crate) fn named_in(
    state: &Value,
    app: &str,
    window: &Window,
    name: &str,
    screen: (i32, i32),
    piled: &HashSet<(i32, i32)>,
) -> Vec<Element> {
    let want = name.trim().to_lowercase();
    // one of a pile has no place of its own: pressing it would press whatever is at that spot
    let mut list: Vec<Element> = unpiled(elements_of(state, app, screen), piled)
        .into_iter()
        .filter(|e| !want.is_empty() && e.name.to_lowercase().contains(&want))
        .collect();
    for e in &mut list {
        e.key = format!("{}#{}", window.id, e.key);
    }
    clip(&mut list, window.rect);
    list
}

/// Whether `app` is a Chromium-family browser whose Blink accessibility on X11 double-applies
/// `_GTK_FRAME_EXTENTS` to `in_web_content` elements.
pub(crate) fn is_chromium(app: &str) -> bool {
    let lower = app.to_ascii_lowercase();
    ["chrome", "chromium", "brave", "edge", "vivaldi", "opera"]
        .iter()
        .any(|b| lower.contains(b))
}

/// Shift `in_web_content: true` elements in `state` by `(-dx, -dy)` to undo Chromium's double-applied
/// X11 `_GTK_FRAME_EXTENTS` shadow offset while keeping browser chrome (tabs, toolbar, address bar) intact.
pub(crate) fn shift_web_content(state: &mut Value, (dx, dy): (i32, i32)) {
    if dx == 0 && dy == 0 {
        return;
    }
    let Some(list) = state.get_mut("elements").and_then(Value::as_array_mut) else {
        return;
    };
    for e in list {
        if e.get("in_web_content").and_then(Value::as_bool) != Some(true) {
            continue;
        }
        let Some(frame) = e.get_mut("frame").and_then(Value::as_object_mut) else {
            continue;
        };
        if let Some(x) = frame.get("x").and_then(Value::as_f64) {
            frame.insert("x".to_owned(), json!(x - f64::from(dx)));
        }
        if let Some(y) = frame.get("y").and_then(Value::as_f64) {
            frame.insert("y".to_owned(), json!(y - f64::from(dy)));
        }
    }
}

impl Native {
    async fn web_offset(&self, w: &Window, app: &str) -> (i32, i32) {
        if !is_chromium(app) && !is_chromium(&w.app) {
            return (0, 0);
        }
        let Some(input) = self.input.clone() else {
            return (0, 0);
        };
        let id = w.id;
        tokio::task::spawn_blocking(move || input.gtk_frame_extents(id))
            .await
            .ok()
            .flatten()
            .unwrap_or((0, 0))
    }

    async fn read_window(
        &self,
        cua: &Cua,
        w: &Window,
        app: &str,
        front: bool,
        screen: (i32, i32),
    ) -> Vec<Element> {
        let (most, ms) = if front {
            (WALK_ELEMENTS, WALK_MS)
        } else {
            (OTHER_ELEMENTS, OTHER_MS)
        };
        // the tree only: the window's own screenshot is a second picture nobody uses (#533)
        let walk = |most: u32, ms: u32| {
            json!({"pid": w.pid, "window_id": w.id, "tree_format": "elements",
                "include_screenshot": false, "max_elements": most, "timeout_ms": ms})
        };
        let own = self.gnome_elements(w.id, None).await;
        let ours = own.is_some();
        let mut state = match own {
            Some(state) => state,
            None => match cua.call("get_window_state", walk(most, ms)).await {
                Ok(state) => state.data,
                Err(_) => return Vec::new(),
            },
        };
        if front
            && cut_short(&state, w.rect)
            && let Ok(whole) = cua
                .call("get_window_state", walk(FIND_ELEMENTS, FIND_MS))
                .await
        {
            state = whole.data;
        }
        let offset = self.web_offset(w, app).await;
        shift_web_content(&mut state, offset);
        let list = elements_of(&state, app, screen);
        let piled = piles(&list);
        let mut list = unpiled(list, &piled);
        lock(&self.behind).piled.insert(w.id, piled);
        for e in &mut list {
            e.key = format!("{}#{}", w.id, e.key);
        }
        // what shows of a window half off the screen is what can be pressed
        clip(&mut list, showing(w.rect, screen));
        // a program whose fields the driver reads already (LibreOffice) is not walked a second time
        let fields = || list.iter().filter(|e| crate::values::readable(&e.role));
        if !ours && fields().next().is_some() && fields().all(|e| e.value.is_empty()) {
            let fields = self.field_texts(w.pid, &frame_name(&state, &w.title)).await;
            crate::values::fill(&mut list, &fields);
        }
        list
    }

    /// What to do with each window behind the one in front: a few are read (not this program's own, not one that gave
    /// nothing a moment ago), one whose part of the screen is unchanged is used again, the rest only cover.
    fn plan(&self, behind: &[Window], now: &Frame, top: Rect) -> Vec<Plan> {
        let cache = lock(&self.behind);
        let mut read = 0;
        behind
            .iter()
            .map(|w| {
                let own = self.own.iter().any(|p| i64::from(*p) == w.pid);
                if own || cache.barren(w) || read >= OTHERS {
                    return Plan::Skip;
                }
                read += 1;
                cache.kept(w, now, top).map_or(Plan::Read, Plan::Kept)
            })
            .collect()
    }

    /// The windows behind, read on the second driver conversation one after another.
    async fn read_behind(
        &self,
        behind: &[Window],
        plans: Vec<Plan>,
        screen: (i32, i32),
    ) -> Vec<Vec<Element>> {
        let mut out = Vec::new();
        for (w, plan) in behind.iter().zip(plans) {
            out.push(match plan {
                Plan::Read => {
                    let got = self.read_window(&self.side, w, &w.app, false, screen).await;
                    if got.is_empty() {
                        lock(&self.behind).found_barren(w);
                    }
                    got
                }
                Plan::Kept(list) => list,
                Plan::Skip => Vec::new(),
            });
        }
        out
    }

    /// The elements of the windows on the screen in `now`: the one in front first (named by the program `front` says),
    /// then the others, read at the same time; what another window covers gets no number.
    pub(crate) async fn elements(&self, front: &App, now: &Frame) -> Vec<Element> {
        #[cfg(target_os = "linux")]
        self.ready_accessibility().await;
        let screen = (now.w as i32, now.h as i32);
        let Ok(listed) = self.windows().await else {
            return Vec::new();
        };
        let Some(picked) = pick_window(&listed, front) else {
            return Vec::new();
        };
        let mut order = stacking(windows_of(&listed), picked);
        if order.is_empty() {
            return Vec::new();
        }
        let mut behind = order.split_off(1);
        let top = order.remove(0);
        // a window wholly under the one in front gives no element a number (the one in front is above all): not read
        behind.retain(|w| !super::visible::inside(w.rect, top.rect));
        let plans = self.plan(&behind, now, top.rect);
        let (first, rest) = tokio::join!(
            self.read_window(&self.cua, &top, &front.program, true, screen),
            self.read_behind(&behind, plans, screen)
        );
        let reads: Vec<Read> = std::iter::once((top, first))
            .chain(behind.into_iter().zip(rest))
            .map(|(window, elements)| Read { window, elements })
            .collect();
        lock(&self.behind).remember(now.clone(), &reads);
        gather(&reads).0
    }

    /// The elements whose text holds `name` in the window in front, the driver walking its whole tree for them alone
    /// (a look walks [`WALK_ELEMENTS`] from the start, 12-12 Gmail's composer was past them), keyed as a look keys them.
    pub(crate) async fn find_named(&self, name: &str) -> Vec<Element> {
        let Some((state, app, top)) = self.tree_with(name).await else {
            return Vec::new();
        };
        // before the first look the screen's size is not known: nothing is left out for being past it
        let screen = match *lock(&self.screen) {
            (0, _) | (_, 0) => (i32::MAX, i32::MAX),
            known => known,
        };
        let piled = lock(&self.behind).piled.get(&top.id).cloned();
        let piled = piled.unwrap_or_default();
        named_in(&state, &app, &top, name, screen, &piled)
    }

    /// The window in front, the program it is of, and what its whole tree holds of `name`.
    pub(super) async fn tree_with(&self, name: &str) -> Option<(Value, String, Window)> {
        #[cfg(target_os = "linux")]
        self.ready_accessibility().await;
        let front = self.front_app().await.ok()?;
        let listed = self.windows().await.ok()?;
        let picked = pick_window(&listed, &front)?;
        let top = stacking(windows_of(&listed), picked).into_iter().next()?;
        if let Some(state) = self.gnome_elements(top.id, Some(name)).await {
            return Some((state, front.program, top));
        }
        let args = json!({"pid": top.pid, "window_id": top.id, "tree_format": "elements",
            "include_screenshot": false, "query": name, "max_elements": FIND_ELEMENTS, "timeout_ms": FIND_MS});
        let mut state = self.cua.call("get_window_state", args).await.ok()?;
        let offset = self.web_offset(&top, &front.program).await;
        shift_web_content(&mut state.data, offset);
        Some((state.data, front.program, top))
    }

    /// The accessibility bus of the desktop, found and switched on the first time it is asked for: a program started while
    /// the tree is off publishes none, so this is asked before the first look and the first action, not only when a
    /// window already shows a field (then nothing ever switched it on, 12-12).
    #[cfg(target_os = "linux")]
    pub(crate) async fn accessibility_bus(&self) -> Option<zbus::Connection> {
        if !self.fields {
            return None;
        }
        let mut a11y = self.a11y.lock().await;
        if !a11y.tried {
            a11y.tried = true;
            let session = self.cua.env_value("DBUS_SESSION_BUS_ADDRESS");
            // programs already open publish theirs once started again
            crate::atspi::switch_on(session.as_deref()).await;
            let given = self.cua.env_value("AT_SPI_BUS_ADDRESS");
            a11y.bus = crate::atspi::bus(given.as_deref(), session.as_deref()).await;
        }
        a11y.bus.clone()
    }

    /// Switch the desktop's accessibility tree on before a look or an action (Linux; elsewhere the driver needs nothing).
    #[cfg(target_os = "linux")]
    pub(crate) async fn ready_accessibility(&self) {
        let _ = self.accessibility_bus().await;
    }

    /// The text of the fields of one window, read from the desktop's accessibility tree (Linux).
    #[cfg(target_os = "linux")]
    async fn field_texts(&self, pid: i64, title: &str) -> Vec<crate::values::Field> {
        let (Some(bus), Ok(pid)) = (self.accessibility_bus().await, u32::try_from(pid)) else {
            return Vec::new();
        };
        crate::atspi::fields(&bus, pid, title).await
    }

    /// Elsewhere the driver reads the fields itself.
    #[cfg(not(target_os = "linux"))]
    fn field_texts(
        &self,
        _pid: i64,
        _title: &str,
    ) -> std::future::Ready<Vec<crate::values::Field>> {
        let _ = (self.fields, &self.a11y);
        std::future::ready(Vec::new())
    }
}

/// The connection to the desktop's accessibility bus, made the first time a field is read.
#[derive(Default)]
pub(crate) struct A11y {
    #[cfg(target_os = "linux")]
    pub(super) tried: bool,
    #[cfg(target_os = "linux")]
    bus: Option<zbus::Connection>,
}

mod front;
#[cfg(test)]
mod tests;
