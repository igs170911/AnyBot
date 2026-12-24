//! The elements of every window on the screen put together (#698): the window in front first, an element another
//! window may cover gets no number (a number promises that a click there lands on it), what a program reports all in
//! one place is dropped (and only that), each window's elements in reading order, and at most [`MAX_ELEMENTS`].

use std::collections::{HashMap, HashSet};

use crate::backend::{Element, Rect};
use crate::table::{MAX_ELEMENTS, listed, operable};

/// A window the driver lists, as far as putting the elements together needs it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Window {
    pub pid: i64,
    pub id: i64,
    pub app: String,
    pub title: String,
    pub rect: Rect,
    /// Higher is closer to the front; `None` when the desktop does not say.
    pub z: Option<i64>,
}

/// One window and the elements read from it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Read {
    pub window: Window,
    pub elements: Vec<Element>,
}

/// How many elements in one place, of at least this many sizes, make a program that does not report where its
/// elements are (GTK 4 on X11 puts each at its window's corner, in its right size).
const PILED: usize = 5;
const PILED_SIZES: usize = 3;
/// A row of the reading order is this many pixels high: elements a few pixels apart on one line read left to right.
const ROW: i32 = 12;

/// Whether window `j` may be in front of window `i` (both indexes of the stacking list, the one in front first). The
/// window in front is above all; between the others only a z order the desktop gives says which is below, and without
/// one either may be above.
fn maybe_above(list: &[Read], j: usize, i: usize) -> bool {
    if j == i || i == 0 {
        // the one in front is covered only by a window the desktop says is above it
        return i == 0
            && j != 0
            && matches!((list[j].window.z, list[0].window.z), (Some(a), Some(b)) if a > b);
    }
    if j == 0 {
        return true;
    }
    match (list[j].window.z, list[i].window.z) {
        (Some(a), Some(b)) => a > b,
        _ => true,
    }
}

/// The elements of window `i` whose middle no other window may cover, and how many were taken away.
fn uncovered(list: &[Read], i: usize) -> (Vec<Element>, usize) {
    let mut hidden = 0;
    let kept = list[i]
        .elements
        .iter()
        .filter(|e| {
            let (x, y) = e.rect.center();
            let covered = (0..list.len())
                .any(|j| maybe_above(list, j, i) && list[j].window.rect.contains(x, y));
            hidden += usize::from(covered);
            !covered
        })
        .cloned()
        .collect();
    (kept, hidden)
}

/// The spots a program piled its elements up on: one that does not say where they are gives them all the same place
/// (GTK 4 on some desktops: the corner of the screen).
pub(crate) fn piles(list: &[Element]) -> HashSet<(i32, i32)> {
    let mut at: HashMap<(i32, i32), Vec<&Element>> = HashMap::new();
    for e in list {
        at.entry((e.rect.x, e.rect.y)).or_default().push(e);
    }
    at.into_iter()
        .filter(|(_, here)| {
            let sizes: HashSet<(i32, i32)> = here.iter().map(|e| (e.rect.w, e.rect.h)).collect();
            let named = here.iter().filter(|e| listed(e)).count();
            here.len() >= PILED && sizes.len() >= PILED_SIZES && named >= PILED_SIZES
        })
        .map(|(p, _)| p)
        .collect()
}

/// The elements without those piled up on `piled` (and without exact repeats); the rest of the list stays.
pub(crate) fn unpiled(list: Vec<Element>, piled: &HashSet<(i32, i32)>) -> Vec<Element> {
    let mut seen = HashSet::new();
    list.into_iter()
        .filter(|e| !piled.contains(&(e.rect.x, e.rect.y)))
        .filter(|e| seen.insert((e.role.clone(), e.name.clone(), e.rect)))
        .collect()
}

/// Top to bottom in rows, left to right in a row; the driver's order where both are the same.
pub(crate) fn reading_order(list: &mut [Element]) {
    list.sort_by_key(|e| (e.rect.y.div_euclid(ROW), e.rect.x));
}

/// Every window's elements as one list (`list` has the window in front first, then the others from the front back),
/// and how many elements another window covers. At most [`MAX_ELEMENTS`] are kept: the ones a person can press or type
/// into first, then the rest of what the model is told of, then the others; the window in front before the others.
pub(crate) fn gather(list: &[Read]) -> (Vec<Element>, usize) {
    let mut hidden = 0;
    let mut windows: Vec<Vec<Element>> = Vec::new();
    for i in 0..list.len() {
        let (mut kept, h) = uncovered(list, i);
        hidden += h;
        reading_order(&mut kept);
        windows.push(kept);
    }
    let all: Vec<(usize, &Element)> = windows
        .iter()
        .enumerate()
        .flat_map(|(w, l)| l.iter().map(move |e| (w, e)))
        .collect();
    // what a person can press or type into first, then the rest of what the model is told of, then the others: on a
    // full page (a mailbox, its composer over it) the composer's 「Send」 must not be left out for the page's headings
    let tier = |e: &Element| match (listed(e), operable(e)) {
        (true, true) => 0,
        (true, false) => 1,
        _ => 2,
    };
    let mut chosen: HashSet<usize> = HashSet::new();
    for pass in 0..3 {
        for (k, (_, e)) in all.iter().enumerate() {
            if chosen.len() < MAX_ELEMENTS && tier(e) == pass {
                chosen.insert(k);
            }
        }
    }
    let out = all
        .into_iter()
        .enumerate()
        .filter(|(k, _)| chosen.contains(k))
        .map(|(_, (_, e))| e.clone())
        .collect();
    (out, hidden)
}

#[cfg(test)]
mod tests;
