//! The windows of a GNOME (Wayland) desktop, read from its accessibility tree. There the driver cannot tell which
//! window is in front, where one is on the screen, or one window of a program from another; it numbers them by their
//! order, so the numbers move when one is closed. The programs say which of their windows is active, GNOME's own shell
//! says where each picture of a window is and what is above what ([`pair`] puts the two together), and a window keeps
//! its number for as long as it is open (INV-screen-13). What comes out has the shape of the driver's answers, so the
//! rest of the screen code is the same everywhere.

mod pair;
mod tree;

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use zbus::Connection;

use crate::atspi::{self, Obj};
use crate::backend::Rect;
use pair::{Actor, Before, Paired, Top};

/// The longest the list of windows may take: a program that hangs must not hold a look up.
const BUDGET: Duration = Duration::from_millis(1200);
/// The longest one program may take to say what windows it has.
const EACH: Duration = Duration::from_millis(500);
/// What GNOME's shell is called, and what it calls the part of its stage the windows are in.
const SHELL: &str = "gnome-shell";
const GROUP: &str = "Window group";
/// Roles of the accessibility tree that are a program's top windows.
const TOPS: &[u32] = &[
    16, // dialog
    23, // frame
    2,  // alert
    19, // file chooser
    69, // window
];

/// A program on the accessibility bus.
struct Program {
    obj: Obj,
    name: String,
    pid: u32,
}

/// A window as the last list had it, to read its elements by its number.
#[derive(Debug, Clone)]
struct Known {
    top: Obj,
    origin: (i32, i32),
    /// The program's menus and lists that are open over the window, and where on the screen each is.
    popups: Vec<(Obj, Rect)>,
    /// Where the window is, is known for sure.
    sure: bool,
}

#[derive(Default)]
struct State {
    /// The number each window was given, by its object, and the last one given.
    ids: HashMap<String, i64>,
    last: i64,
    /// Which picture of the shell a window was seen to be, and which window was in front.
    before: Before,
    windows: HashMap<i64, Known>,
}

/// The windows of the desktop and what is remembered of them.
#[derive(Default)]
pub(crate) struct Gnome {
    state: Mutex<State>,
}

/// The elements of a window to be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Want<'a> {
    /// What shows of it.
    Showing,
    /// What has this in its name, out of sight too.
    Named(&'a str),
}

pub(crate) fn key(o: &Obj) -> String {
    format!("{}{}", o.0, o.1.as_str())
}

impl Gnome {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The open windows in the shape of the driver's `list_windows`, with `active` on the one in front; `None` when this
    /// is not GNOME or it does not answer.
    pub(crate) async fn list(&self, bus: &Connection) -> Option<Value> {
        let (tops, actors) = tokio::time::timeout(BUDGET, everything(bus)).await.ok()??;
        let before = self.state().before.clone();
        let paired = pair::pair(&tops, &actors, &before);
        let mut state = self.state();
        state.remember(&tops, &paired);
        let list: Vec<Value> = paired
            .iter()
            .map(|p| {
                let t = &tops[p.top];
                json!({
                    "app_name": t.app, "title": t.title, "pid": t.pid,
                    "window_id": state.ids.get(&t.key), "is_on_screen": p.shown,
                    "active": p.active, "z_index": p.z,
                    "bounds": {"x": p.rect.x, "y": p.rect.y, "width": p.rect.w, "height": p.rect.h},
                })
            })
            .collect();
        Some(json!({ "windows": list }))
    }

    /// The elements of window `id` in the shape of the driver's `get_window_state`, in the screen's pixels; `None` when
    /// the last list has no such window.
    pub(crate) async fn elements(
        &self,
        bus: &Connection,
        id: i64,
        want: Want<'_>,
    ) -> Option<Value> {
        let w = self.state().windows.get(&id).cloned()?;
        // a window that may be in one of two places is not pressed into: it gives no elements until it was in front
        if !w.sure {
            return Some(json!({ "elements": [] }));
        }
        let mut list = Vec::new();
        for (popup, _) in &w.popups {
            list.extend(tree::read(bus, popup, want, w.origin, &[]).await);
        }
        let over: Vec<Rect> = w.popups.iter().map(|(_, r)| *r).collect();
        list.extend(tree::read(bus, &w.top, want, w.origin, &over).await);
        Some(json!({ "elements": list }))
    }
}

impl State {
    fn remember(&mut self, tops: &[Top], paired: &[Paired]) {
        self.ids.retain(|k, _| tops.iter().any(|t| t.key == *k));
        self.windows.clear();
        self.before.pairs.clear();
        for p in paired {
            let t = &tops[p.top];
            let id = *self.ids.entry(t.key.clone()).or_insert_with(|| {
                self.last += 1;
                self.last
            });
            if p.known {
                let pairs = &mut self.before.pairs;
                pairs.insert(t.key.clone(), p.actor.clone());
            }
            if p.active {
                self.before.front = Some(t.key.clone());
            }
            let known = Known {
                top: t.obj.clone(),
                origin: (p.origin.0, p.origin.1),
                popups: p
                    .popups
                    .iter()
                    .map(|(i, r)| (tops[*i].obj.clone(), *r))
                    .collect(),
                sure: p.sure,
            };
            self.windows.insert(id, known);
        }
    }
}

/// Every program's top windows, and the shell's pictures of windows from the lowest up.
async fn everything(bus: &Connection) -> Option<(Vec<Top>, Vec<Actor>)> {
    let apps = atspi::children(bus, &atspi::registry()?).await?;
    let programs = atspi::each(bus, apps, |c, o| async move {
        let asked = async {
            let name = atspi::name(&c, &o).await?;
            let pid = atspi::pid(&c, &o).await?;
            Some(Program { obj: o, name, pid })
        };
        tokio::time::timeout(EACH, asked).await.ok()?
    })
    .await;
    let programs: Vec<Program> = programs.into_iter().flatten().collect();
    let shell = programs.iter().find(|p| p.name == SHELL)?.obj.clone();
    let others: Vec<Program> = programs.into_iter().filter(|p| p.name != SHELL).collect();
    let (actors, tops) = tokio::join!(
        actors(bus, &shell),
        atspi::each(bus, others, |c, p| async move {
            tokio::time::timeout(EACH, tops_of(&c, &p))
                .await
                .unwrap_or_default()
        })
    );
    Some((tops.into_iter().flatten().collect(), actors?))
}

async fn tops_of(bus: &Connection, p: &Program) -> Vec<Top> {
    let mut out = Vec::new();
    for o in atspi::children(bus, &p.obj).await.unwrap_or_default() {
        let (role, name, states, rect) = tokio::join!(
            atspi::role(bus, &o),
            atspi::name(bus, &o),
            atspi::states(bus, &o),
            atspi::place(bus, &o, atspi::SCREEN),
        );
        let Some(rect) = rect.filter(|r| r.w > 1 && r.h > 1) else {
            continue;
        };
        if role.is_some_and(|r| TOPS.contains(&r)) {
            out.push(Top {
                key: key(&o),
                obj: o,
                app: p.name.clone(),
                pid: p.pid,
                title: name.unwrap_or_default(),
                rect,
                active: states.has(atspi::ACTIVE),
            });
        }
    }
    out
}

/// The shell's pictures of windows: stage → its one group → the group of the windows → each window.
async fn actors(bus: &Connection, shell: &Obj) -> Option<Vec<Actor>> {
    let stage = atspi::children(bus, shell).await?.into_iter().next()?;
    let ui = atspi::children(bus, &stage).await?.into_iter().next()?;
    let mut group = None;
    for o in atspi::children(bus, &ui).await? {
        if atspi::name(bus, &o).await.as_deref() == Some(GROUP) {
            group = Some(o);
            break;
        }
    }
    let windows = atspi::children(bus, &group?).await?;
    let read = atspi::each(bus, windows, |c, o| async move {
        // the desktop's background has no name
        let name = atspi::name(&c, &o).await.unwrap_or_default();
        let rect = atspi::place(&c, &o, atspi::SCREEN).await?;
        let shown = atspi::states(&c, &o).await.has(atspi::SHOWING);
        let mut surfaces = Vec::new();
        for holder in atspi::children(&c, &o).await.unwrap_or_default() {
            for s in atspi::children(&c, &holder).await.unwrap_or_default() {
                surfaces.extend(atspi::place(&c, &s, atspi::SCREEN).await);
            }
        }
        (!name.is_empty()).then(|| Actor {
            key: key(&o),
            rect,
            shown,
            surfaces,
        })
    })
    .await;
    Some(read.into_iter().flatten().collect())
}

#[cfg(test)]
mod tests;
