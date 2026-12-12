//! What one Bot has seen of the screen: the numbers of the elements, which
//! stay the same for as long as the element is there (FR-scr-1), and are
//! the Bot's own (FR-scr-2), and what changed since its last look.

use std::collections::HashMap;

use crate::backend::{App, Element, Rect, Shot};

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
    /// Not one pixel and not one element differs.
    pub same: bool,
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
    let role = e.role.to_lowercase();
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
        let mut d = Delta {
            first: !self.seen,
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
                Some(_) => None,
            };
            if let Some(list) = change {
                moved = true;
                if listed(&e.el) {
                    list.push(shown(e.n, &e.el));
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
        d.same = self.seen && self.print == print && d.front.is_none() && !moved;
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
mod tests {
    use super::*;
    use crate::frame::Frame;

    fn el(key: &str, name: &str, x: i32) -> Element {
        Element {
            key: key.into(),
            role: "button".into(),
            name: name.into(),
            rect: Rect {
                x,
                y: 10,
                w: 50,
                h: 20,
            },
            ..Element::default()
        }
    }

    fn shot(els: Vec<Element>, color: u8, front: &str) -> Shot {
        Shot {
            frame: Frame::new(400, 300, [color; 4]),
            elements: els,
            front: App {
                program: front.into(),
                title: String::new(),
            },
        }
    }

    // FR-scr-1
    #[test]
    fn an_element_keeps_its_number_for_as_long_as_it_is_there_and_numbers_are_not_reused() {
        let mut t = Table::default();
        let d = t.update(&shot(
            vec![el("a", "儲存", 0), el("b", "取消", 100)],
            1,
            "calc",
        ));
        assert!(d.first);
        assert_eq!(
            t.view().by_number(1).map(|n| n.el.name.as_str()),
            Some("儲存")
        );
        t.update(&shot(
            vec![el("b", "取消", 100), el("c", "新", 200)],
            1,
            "calc",
        ));
        assert_eq!(t.view().by_number(2).map(|n| n.el.key.as_str()), Some("b"));
        assert_eq!(t.view().by_number(3).map(|n| n.el.key.as_str()), Some("c"));
        assert!(t.view().by_number(1).is_none());
        // `a` returns: a number nobody else holds
        t.update(&shot(vec![el("a", "儲存", 0)], 1, "calc"));
        assert_eq!(t.view().by_number(4).map(|n| n.el.key.as_str()), Some("a"));
    }

    // FR-scr-1
    #[test]
    fn what_changed_is_told_from_the_last_look() {
        let mut t = Table::default();
        t.update(&shot(vec![el("a", "A", 0), el("b", "B", 100)], 1, "calc"));
        let d = t.update(&shot(
            vec![el("b", "B2", 100), el("c", "C", 200)],
            2,
            "files",
        ));
        assert_eq!(d.added, ["[3] C"]);
        assert_eq!(d.gone, ["[1] A"]);
        assert_eq!(d.changed, ["[2] B2"]);
        assert_eq!(d.front, Some(("calc".into(), "files".into())));
        assert!(!d.same && !d.first);
        let d = t.update(&shot(
            vec![el("b", "B2", 100), el("c", "C", 200)],
            2,
            "files",
        ));
        assert!(d.same);
        assert_eq!(t.front().map(|a| a.program.as_str()), Some("files"));
    }

    // FR-scr-1
    #[test]
    fn holders_and_placeholders_are_not_listed_but_fields_buttons_text_and_pictures_are() {
        let e = |role: &str, name: &str| Element {
            key: "p".into(),
            role: role.into(),
            name: name.into(),
            rect: Rect {
                x: 0,
                y: 0,
                w: 10,
                h: 10,
            },
            ..Element::default()
        };
        for no in [
            e("frame", "Sign up - Chromium"),
            e("document web", "Sign up"),
            e("panel", "\u{fffc}\u{fffc}"),
            e("section", ""),
            e("filler", " "),
        ] {
            assert!(!listed(&no), "{no:?}");
        }
        for yes in [
            e("entry", ""),
            e("button", "註冊"),
            e("heading", "請輸入驗證碼"),
            e("panel", "還有欄位沒填好"),
            e("canvas", ""),
            e("check box", "我同意"),
        ] {
            assert!(listed(&yes), "{yes:?}");
        }
        // a change to something not listed still counts as a change, but is not named
        let mut t = Table::default();
        t.update(&shot(vec![e("panel", "")], 1, "a"));
        let mut p = e("panel", "\u{fffc}");
        p.key = "p2".into();
        let d = t.update(&shot(vec![p], 1, "a"));
        assert!(!d.same && d.added.is_empty());
    }

    #[test]
    fn only_what_is_on_the_screen_is_numbered_and_no_more_than_the_limit() {
        let mut t = Table::default();
        let mut els = vec![el("off", "off", 5000)];
        els.extend((0..200).map(|i| el(&format!("k{i}"), "x", i % 300)));
        t.update(&shot(els, 1, "a"));
        assert_eq!(t.view().0.len(), MAX_ELEMENTS);
        assert!(t.view().0.iter().all(|e| e.el.key != "off"));
    }

    #[test]
    fn an_element_is_found_by_number_by_name_and_by_point() {
        let mut t = Table::default();
        let mut big = el("bg", "視窗", 0);
        big.rect = Rect {
            x: 0,
            y: 0,
            w: 400,
            h: 300,
        };
        t.update(&shot(
            vec![
                big,
                el("a", "儲存檔案", 10),
                el("b", "儲存", 100),
                el("c", "Cancel", 200),
            ],
            1,
            "a",
        ));
        assert_eq!(t.view().by_name("儲存").len(), 1);
        assert_eq!(t.view().by_name("儲").len(), 2);
        assert_eq!(t.view().by_name("cancel").len(), 1);
        assert!(t.view().by_name("nope").is_empty());
        assert_eq!(t.view().at(110, 15).map(|e| e.el.key.as_str()), Some("b"));
        assert_eq!(t.view().at(300, 200).map(|e| e.el.key.as_str()), Some("bg"));
        assert!(t.view().at(500, 500).is_none());
    }

    #[test]
    fn split_panes_are_not_listed_and_multiple_exact_names_exclude_substrings() {
        let mut t = Table::default();
        let pane = Element {
            key: "sp".into(),
            role: "split pane".into(),
            value: "170.0".into(),
            rect: Rect {
                x: 0,
                y: 0,
                w: 300,
                h: 200,
            },
            ..Element::default()
        };
        assert!(!listed(&pane));
        t.update(&shot(
            vec![
                el("f1", "File", 10),
                el("f2", "File", 80),
                el("f3", "File System", 160),
            ],
            1,
            "a",
        ));
        let found = t.view().by_name("File");
        assert_eq!(found.len(), 2);
        assert!(found.iter().all(|e| e.el.name == "File"));
    }

    #[test]
    fn rectangles_are_shown_in_the_pixels_the_model_sees() {
        let r = shown_rect(
            Rect {
                x: 250,
                y: 100,
                w: 5,
                h: 1,
            },
            2.5,
        );
        assert_eq!((r.x, r.y, r.w, r.h), (100, 40, 2, 1));
    }
}
