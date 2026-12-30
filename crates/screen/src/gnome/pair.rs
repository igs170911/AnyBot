//! Which of the shell's pictures is which program's window. A program knows its window's title, its size and whether it
//! is the active one, not where it is; the shell knows where each picture is and what is above what, not whose it is.

use std::collections::{HashMap, HashSet};

use crate::atspi::Obj;
use crate::backend::Rect;

/// A program's top window as the program tells it; one without a title is a menu or a list the program opened.
#[derive(Debug, Clone)]
pub(super) struct Top {
    pub key: String,
    pub obj: Obj,
    pub app: String,
    pub pid: u32,
    pub title: String,
    /// Its place in the program's own coordinates (a window's corner is `0,0`, a menu's is where it is over it).
    pub rect: Rect,
    pub active: bool,
}

/// The shell's picture of a window, in the screen's pixels.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Actor {
    pub key: String,
    pub rect: Rect,
    /// Not put away, and on the workspace that shows.
    pub shown: bool,
    /// The surfaces it is made of: the window itself, and lists open over it.
    pub surfaces: Vec<Rect>,
}

/// A program's window with its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Paired {
    /// Which of the tops.
    pub top: usize,
    pub actor: String,
    /// Where the window's own `0,0` is on the screen.
    pub origin: (i32, i32),
    pub rect: Rect,
    pub shown: bool,
    pub active: bool,
    pub z: usize,
    /// Its place is known, not one of several it may have.
    pub sure: bool,
    /// It is this very picture, not another of the size in the same place.
    pub known: bool,
    /// The menus and lists open over it: which of the tops, and where on the screen.
    pub popups: Vec<(usize, Rect)>,
}

/// The most a picture is wider and taller than its window: the shadow around it.
const SHADOW: i32 = 160;
/// How far a menu's place may be off.
const NEAR: u32 = 3;
/// No screen reaches this far.
const FAR: i32 = 1 << 20;

/// Whether the picture can be the window's. One the shell never drew has a place and a size far outside any screen.
fn fits(top: &Top, actor: &Actor) -> bool {
    let room = |a: i32, t: i32| t > 0 && (0..=SHADOW).contains(&a.saturating_sub(t));
    let (a, t) = (actor.rect, top.rect);
    room(a.w, t.w) && room(a.h, t.h) && [a.x, a.y].iter().all(|v| (-FAR..FAR).contains(v))
}

/// The window without the shadow, which is as wide on both sides.
fn inner(top: &Top, actor: &Actor) -> Rect {
    Rect {
        x: actor.rect.x + (actor.rect.w - top.rect.w) / 2,
        y: actor.rect.y + (actor.rect.h - top.rect.h) / 2,
        w: top.rect.w,
        h: top.rect.h,
    }
}

fn near(a: Rect, b: Rect) -> bool {
    [(a.x, b.x), (a.y, b.y), (a.w, b.w), (a.h, b.h)]
        .iter()
        .all(|(p, q)| p.abs_diff(*q) <= NEAR)
}

/// What earlier lists found out.
#[derive(Debug, Clone, Default)]
pub(super) struct Before {
    /// Which picture each window is.
    pub pairs: HashMap<String, String>,
    /// The window that was in front last.
    pub front: Option<String>,
}

/// The window in front: the one that says so or, when a menu has the keys, the one of that program that was in front
/// before the menu came.
fn front_of(tops: &[Top], named: &[usize], before: &Before) -> Option<usize> {
    let active = tops.iter().position(|t| t.active)?;
    if named.contains(&active) {
        return Some(active);
    }
    let was = |i: &usize| Some(&tops[*i].key) == before.front.as_ref();
    let last = named.iter().copied().find(was)?;
    (tops[last].pid == tops[active].pid).then_some(last)
}

/// The windows of `tops` with their places among `actors` (from the lowest up). A window no picture fits is not on the
/// desktop and is left out.
pub(super) fn pair(tops: &[Top], actors: &[Actor], before: &Before) -> Vec<Paired> {
    let named: Vec<usize> = (0..tops.len())
        .filter(|&i| !tops[i].title.is_empty())
        .collect();
    let mut taken: HashSet<usize> = HashSet::new();
    // which window, which picture, whether its place is sure and whether it is that very picture
    let mut found: Vec<(usize, usize, bool, bool)> = Vec::new();
    for &i in &named {
        let known = before.pairs.get(&tops[i].key);
        let at = known.and_then(|k| actors.iter().position(|a| a.key == *k));
        if let Some(a) = at
            && fits(&tops[i], &actors[a])
            && taken.insert(a)
        {
            found.push((i, a, true, true));
        }
    }
    // the window in front is the highest picture it fits
    if let Some(i) = front_of(tops, &named, before)
        && !found.iter().any(|f| f.0 == i)
        && let Some(a) = (0..actors.len())
            .rev()
            .find(|&a| actors[a].shown && !taken.contains(&a) && fits(&tops[i], &actors[a]))
    {
        taken.insert(a);
        found.push((i, a, true, true));
    }
    let left: Vec<usize> = named
        .into_iter()
        .filter(|i| !found.iter().any(|f| f.0 == *i))
        .collect();
    let free: Vec<usize> = (0..actors.len()).filter(|a| !taken.contains(a)).collect();
    for &i in &left {
        let may = || free.iter().copied().filter(|&a| fits(&tops[i], &actors[a]));
        let Some(a) = may().rfind(|a| !taken.contains(a)) else {
            continue;
        };
        // several windows of a size: which is which does not matter while they are all in one place
        let one_place =
            may().all(|m| (actors[m].rect, actors[m].shown) == (actors[a].rect, actors[a].shown));
        let rivals = left.iter().filter(|&&o| fits(&tops[o], &actors[a]));
        let known = may().count() == 1 && rivals.count() == 1;
        taken.insert(a);
        found.push((i, a, one_place, known));
    }
    let mut out: Vec<Paired> = found
        .into_iter()
        .map(|(top, a, sure, known)| {
            let rect = inner(&tops[top], &actors[a]);
            Paired {
                top,
                actor: actors[a].key.clone(),
                origin: (
                    rect.x.saturating_sub(tops[top].rect.x),
                    rect.y.saturating_sub(tops[top].rect.y),
                ),
                rect,
                shown: actors[a].shown,
                active: tops[top].active,
                z: a,
                sure,
                known,
                popups: Vec::new(),
            }
        })
        .collect();
    out.sort_by_key(|p| p.z);
    popups(tops, actors, &mut out);
    out
}

/// Put each open menu with the window it is over: a program keeps the ones it closed, but the shell has no picture there.
fn popups(tops: &[Top], actors: &[Actor], windows: &mut [Paired]) {
    let shown: Vec<Rect> = actors
        .iter()
        .filter(|a| a.shown)
        .flat_map(|a| std::iter::once(a.rect).chain(a.surfaces.iter().copied()))
        .collect();
    for (i, t) in tops.iter().enumerate().filter(|(_, t)| t.title.is_empty()) {
        let over = |w: &Paired| Rect {
            x: t.rect.x.saturating_add(w.origin.0),
            y: t.rect.y.saturating_add(w.origin.1),
            ..t.rect
        };
        let mine = |w: &Paired| {
            w.shown && tops[w.top].pid == t.pid && shown.iter().any(|r| near(*r, over(w)))
        };
        let may = windows.iter().filter(|w| mine(w)).count();
        let Some(w) = windows.iter_mut().rev().find(|w| mine(w)) else {
            continue;
        };
        let at = over(w);
        w.popups.push((i, at));
        if may == 1 || w.known {
            // the keys go to the menu: the window it is over is the one in front
            w.active |= t.active;
        } else {
            // one of several in the same place: nothing is said of what may be another window's
            w.sure = false;
        }
    }
}

#[cfg(test)]
mod tests;
