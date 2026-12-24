//! Tests of the numbers and the list of changes.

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

#[test]
fn a_box_ticked_a_tab_chosen_or_let_go_is_told_and_the_focus_is_not() {
    let with = |states: &[&str]| {
        let mut e = el("a", "Agree", 0);
        e.states = states.iter().map(|s| (*s).to_owned()).collect();
        shot(vec![e], 1, "form")
    };
    let mut t = Table::default();
    t.update(&with(&[]));
    let d = t.update(&with(&["selected", "focused"]));
    assert_eq!(d.changed, ["[1] Agree [selected]"]);
    assert!(!d.same);
    assert_eq!(t.update(&with(&[])).changed, ["[1] Agree [取消 selected]"]);
    let d = t.update(&with(&["focused"]));
    assert!(d.changed.is_empty() && d.same);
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
