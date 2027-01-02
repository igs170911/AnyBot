//! What one Bot has seen of the screen: the numbers of the elements, which
//! stay the same for as long as the element is there (FR-scr-1), and are
//! the Bot's own (FR-scr-2), and what changed since its last look.

use std::collections::HashMap;

use crate::backend::{App, Element, Rect, Shot};
use crate::blind::{Pictures, unread};

/// At most this many elements are numbered (FR-scr-1).
pub const MAX_ELEMENTS: usize = 150;

/// An element with its number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Numbered {
    pub n: u32,
    pub el: Element,
}

/// The numbered elements of one look, and how to find one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct View(pub Vec<Numbered>);

impl View {
    /// The element with number `n`.
    pub fn by_number(&self, n: u32) -> Option<&Numbered> {
        self.0.iter().find(|e| e.n == n)
    }

    /// The elements whose text holds `name`, ignoring case; an exact match comes first alone.
    pub fn by_name(&self, name: &str) -> Vec<&Numbered> {
        let want = name.trim().to_lowercase();
        let exact: Vec<&Numbered> = self
            .0
            .iter()
            .filter(|e| e.el.name.to_lowercase() == want)
            .collect();
        if !exact.is_empty() {
            return exact;
        }
        self.0
            .iter()
            .filter(|e| e.el.name.to_lowercase().contains(&want))
            .collect()
    }

    /// The smallest element that holds the point.
    pub fn at(&self, x: i32, y: i32) -> Option<&Numbered> {
        self.0
            .iter()
            .filter(|e| e.el.rect.contains(x, y))
            .min_by_key(|e| e.el.rect.area())
    }
}

/// How the screen is different from the Bot's last look.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Delta {
    /// There was no last look.
    pub first: bool,
    /// Not one pixel and not one element differs (of a window nothing can be read of: it is the picture it was).
    pub same: bool,
    /// Nothing could be read of the window in front: the number of the picture it is (INV-screen-16).
    pub picture: Option<u32>,
    /// The program in front before and now, when it changed.
    pub front: Option<(String, String)>,
    pub added: Vec<String>,
    pub gone: Vec<String>,
    pub changed: Vec<String>,
}

/// One Bot's table.
#[derive(Debug, Default)]
pub struct Table {
    next: u32,
    keys: HashMap<String, u32>,
    last: View,
    front: App,
    print: u64,
    pictures: Pictures,
    picture: Option<u32>,
    seen: bool,
}

/// Roles that only hold other elements: listed only when they carry text of their own that nothing else says.
const HOLDERS: &[&str] = &[
    "frame",
    "panel",
    "section",
    "document",
    "filler",
    "tool bar",
    "grouping",
    "group",
    "scroll pane",
    "split pane",
    "layered pane",
    "root pane",
    "window",
    "application",
];

/// Roles that hold other elements, named only by their exact role (`list` would also be a `list box`): listed only with
/// text of their own. A web page gives a `list item`, `landmark` or `header` with only placeholders for each part of
/// it, and 12-12 those filled the list while the 「Send」 of Proton's composer was left out.
const EXACT_HOLDERS: &[&str] = &[
    "list",
    "list item",
    "landmark",
    "header",
    "footer",
    "page tab list",
    "notification",
    "article",
    "description list",
];

/// Roles a person does something with (press, type into, pick, tick): kept first when there are too many to list.
const OPERABLE: &[&str] = &[
    "button",
    "entry",
    "text",
    "link",
    "check",
    "radio",
    "combo",
    "menu item",
    "tab",
    "slider",
    "spin",
    "switch",
    "password",
    "list box",
    "option",
];

/// Whether `e` is something a person does something with (a button, a field, a link…), not only text or a holder.
pub fn operable(e: &Element) -> bool {
    is_operable(&e.role)
}

/// The same for a role alone.
pub(crate) fn is_operable(role: &str) -> bool {
    let role = role.to_lowercase();
    OPERABLE.iter().any(|o| role.contains(o)) && role != "page tab list"
}

/// Whether `text` says nothing: empty, or only the placeholders a desktop puts for its children (`￼`).
fn blank(text: &str) -> bool {
    text.chars().all(|c| c == '\u{fffc}' || c.is_whitespace())
}

/// Whether the model is told of `e` (OLD AnyBot's `interactive_only`): a holder (a window's frame, a page's document,
/// a panel) only when it has its own text, and never the window's frame or page, whose title the header says; nothing
/// whose only text is placeholders. Everything is still numbered and found by name, number or point.
pub fn listed(e: &Element) -> bool {
    let role = e.role.to_lowercase();
    let holder = HOLDERS.iter().any(|h| role.contains(h)) || EXACT_HOLDERS.contains(&role.as_str());
    let whole = role.contains("frame") || role.contains("document") || role.contains("split pane");
    let says = !blank(&e.name) || !blank(&e.value);
    let picture = role.contains("canvas") || role.contains("image");
    !whole && (says || (!holder && !role.is_empty()) || picture)
}

/// An element as the lists of changes name it: its number and its text (or its role).
fn shown(n: u32, e: &Element) -> String {
    let what = if blank(&e.name) { &e.role } else { &e.name };
    if blank(&e.value) {
        format!("[{n}] {what}")
    } else {
        format!("[{n}] {what}{}「{}」", crate::words::FIELD_VALUE, e.value)
    }
}

/// The states of an element an action is for (a box ticked, a tab chosen, a list opened), not where the focus is.
fn marks_of(e: &Element) -> Vec<&str> {
    let states = e.states.iter().map(String::as_str);
    states.filter(|s| *s != "focused").collect()
}

/// The marks of an element that changed as the list of changes says them: the ones it has, and the ones it lost.
fn marked(old: Option<Vec<&str>>, now: &[&str]) -> String {
    let old = old.unwrap_or_default();
    let lost: Vec<&str> = old.into_iter().filter(|m| !now.contains(m)).collect();
    let mut out = String::new();
    if !now.is_empty() {
        out.push_str(&format!(" [{}]", now.join(",")));
    }
    if !lost.is_empty() {
        out.push_str(&crate::words::no_longer(&lost));
    }
    out
}

fn on_screen(e: &Element, w: u32, h: u32) -> bool {
    let (w, h) = (
        i32::try_from(w).unwrap_or(i32::MAX),
        i32::try_from(h).unwrap_or(i32::MAX),
    );
    e.rect.w > 0
        && e.rect.h > 0
        && e.rect.x < w
        && e.rect.y < h
        && e.rect.x + e.rect.w > 0
        && e.rect.y + e.rect.h > 0
}

impl Table {
    /// Take a new look: number what is on the screen (the same element keeps its number) and say what changed.
    pub fn update(&mut self, shot: &Shot) -> Delta {
        let print = shot.frame.fingerprint();
        let mut keys = HashMap::new();
        let mut now = Vec::new();
        for e in shot
            .elements
            .iter()
            .filter(|e| on_screen(e, shot.frame.w, shot.frame.h))
            .take(MAX_ELEMENTS)
        {
            let n = self.keys.get(&e.key).copied().unwrap_or_else(|| {
                self.next += 1;
                self.next
            });
            keys.insert(e.key.clone(), n);
            now.push(Numbered { n, el: e.clone() });
        }
        let picture = if unread(shot) {
            Some(self.pictures.number(&shot.frame))
        } else {
            self.pictures.forget();
            None
        };
        let mut d = Delta {
            first: !self.seen,
            picture,
            ..Delta::default()
        };
        if self.seen && self.front.program != shot.front.program {
            d.front = Some((self.front.program.clone(), shot.front.program.clone()));
        }
        let mut moved = false;
        for e in &now {
            let change = match self.last.by_number(e.n) {
                None => Some(&mut d.added),
                Some(o) if o.el.name != e.el.name || o.el.value != e.el.value => {
                    Some(&mut d.changed)
                }
                Some(o) if marks_of(&o.el) != marks_of(&e.el) => Some(&mut d.changed),
                Some(_) => None,
            };
            if let Some(list) = change {
                moved = true;
                if listed(&e.el) {
                    let old = self.last.by_number(e.n).map(|o| marks_of(&o.el));
                    list.push(shown(e.n, &e.el) + &marked(old, &marks_of(&e.el)));
                }
            }
        }
        let gone: Vec<&Numbered> = self
            .last
            .0
            .iter()
            .filter(|o| !now.iter().any(|e| e.n == o.n))
            .collect();
        moved |= !gone.is_empty();
        d.gone = gone
            .into_iter()
            .filter(|o| listed(&o.el))
            .map(|o| shown(o.n, &o.el))
            .collect();
        let still = self.print == print || (picture.is_some() && self.picture == picture);
        d.same = self.seen && still && d.front.is_none() && !moved;
        self.picture = picture;
        self.keys = keys;
        self.last = View(now);
        self.front = shot.front.clone();
        self.print = print;
        self.seen = true;
        d
    }

    /// The numbered elements of the last look.
    pub fn view(&self) -> &View {
        &self.last
    }

    /// The program in front at the last look; `None` before the first.
    pub fn front(&self) -> Option<&App> {
        self.seen.then_some(&self.front)
    }
}

/// `r` in the pixels the model sees, `scale` screen pixels to one of them.
pub fn shown_rect(r: Rect, scale: f64) -> Rect {
    let f = |v: i32| (f64::from(v) / scale).round() as i32;
    Rect {
        x: f(r.x),
        y: f(r.y),
        w: f(r.w).max(1),
        h: f(r.h).max(1),
    }
}

#[cfg(test)]
mod tests;
