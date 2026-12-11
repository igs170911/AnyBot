//! Reading the elements of every window on the screen (#698): the windows the driver lists on the screen, the one in
//! front read with the whole budget and a few others with a small one, put together by [`crate::gather`]; on Linux
//! the fields' text comes from the accessibility tree.

use serde_json::{Value, json};

use super::{Native, elements_of, pick_window};
use crate::backend::{App, Element, Rect};
use crate::gather::{Read, Window, gather, unpiled};

/// The most elements one read of the window in front walks, and the most milliseconds it may take: every action reads
/// it once, and a page's whole tree takes over a second (#533).
const WALK_ELEMENTS: u32 = 250;
const WALK_MS: u32 = 3000;
/// The windows behind it: how many are read, and a smaller budget each, so a look does not take much longer.
const OTHERS: usize = 3;
const OTHER_ELEMENTS: u32 = 120;
const OTHER_MS: u32 = 800;
/// A window behind that gave no elements is not read again for this long (each read of one costs half a second).
const BARREN: std::time::Duration = std::time::Duration::from_secs(60);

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

impl Native {
    async fn read_window(
        &self,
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
        let args = json!({"pid": w.pid, "window_id": w.id, "tree_format": "elements",
            "include_screenshot": false, "max_elements": most, "timeout_ms": ms});
        let Ok(state) = self.cua.call("get_window_state", args).await else {
            return Vec::new();
        };
        let mut list = unpiled(elements_of(&state.data, app, screen));
        for e in &mut list {
            e.key = format!("{}#{}", w.id, e.key);
        }
        // a program whose fields the driver reads already (LibreOffice) is not walked a second time
        let fields = || list.iter().filter(|e| crate::values::readable(&e.role));
        if fields().next().is_some() && fields().all(|e| e.value.is_empty()) {
            let fields = self
                .field_texts(w.pid, &frame_name(&state.data, &w.title))
                .await;
            crate::values::fill(&mut list, &fields);
        }
        list
    }

    /// The elements of the windows on the screen: the one in front first (named by the program `front` says), then
    /// the others; what another window covers gets no number.
    pub(crate) async fn elements(&self, front: &App, screen: (i32, i32)) -> Vec<Element> {
        let Ok(listed) = self.cua.call("list_windows", json!({})).await else {
            return Vec::new();
        };
        let Some(picked) = pick_window(&listed.data, front) else {
            return Vec::new();
        };
        let order = stacking(windows_of(&listed.data), picked);
        let mut reads = Vec::new();
        let mut others = 0;
        for (i, w) in order.into_iter().enumerate() {
            // this program's own windows are never pressed into, but they still cover what is under them
            let own = self.own.iter().any(|p| i64::from(*p) == w.pid);
            let barren = super::lock(&self.barren)
                .get(&w.id)
                .is_some_and(|t| t.elapsed() < BARREN);
            let read = i == 0 || (!own && !barren && others < OTHERS);
            others += usize::from(i > 0 && read);
            let elements = match (i, read) {
                (0, _) => self.read_window(&w, &front.program, true, screen).await,
                (_, true) => {
                    let app = w.app.clone();
                    let got = self.read_window(&w, &app, false, screen).await;
                    if got.is_empty() {
                        super::lock(&self.barren).insert(w.id, std::time::Instant::now());
                    }
                    got
                }
                _ => Vec::new(),
            };
            reads.push(Read {
                window: w,
                elements,
            });
        }
        gather(&reads).0
    }

    /// The text of the fields of one window, read from the desktop's accessibility tree (Linux; the first time, the
    /// desktop is asked to have programs publish their trees).
    #[cfg(target_os = "linux")]
    async fn field_texts(&self, pid: i64, title: &str) -> Vec<crate::values::Field> {
        if !self.fields {
            return Vec::new();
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
        let (Some(bus), Ok(pid)) = (a11y.bus.clone(), u32::try_from(pid)) else {
            return Vec::new();
        };
        drop(a11y);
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
    tried: bool,
    #[cfg(target_os = "linux")]
    bus: Option<zbus::Connection>,
}

#[cfg(test)]
mod tests;
