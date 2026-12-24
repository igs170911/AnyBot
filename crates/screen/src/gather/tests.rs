use proptest::prelude::*;

use super::*;

fn el(role: &str, name: &str, x: i32, y: i32, w: i32, h: i32) -> Element {
    Element {
        key: format!("{role}|{name}|{x}|{y}"),
        role: role.into(),
        name: name.into(),
        rect: Rect { x, y, w, h },
        ..Element::default()
    }
}

fn win(id: i64, x: i32, y: i32, w: i32, h: i32, z: Option<i64>) -> Window {
    Window {
        pid: id,
        id,
        app: format!("app{id}"),
        rect: Rect { x, y, w, h },
        z,
        ..Window::default()
    }
}

fn names(list: &[Element]) -> Vec<&str> {
    list.iter().map(|e| e.name.as_str()).collect()
}

#[test]
fn an_element_another_window_covers_gets_no_number_and_the_front_window_is_never_covered() {
    // the window in front (a dialog) over the middle of a big window behind it
    let front = Read {
        window: win(1, 100, 100, 200, 200, None),
        elements: vec![el("push button", "OK", 150, 150, 40, 20)],
    };
    let back = Read {
        window: win(2, 0, 0, 1000, 800, None),
        elements: vec![
            el("push button", "under the dialog", 180, 180, 20, 20),
            el("push button", "beside it", 500, 500, 40, 20),
        ],
    };
    let (list, hidden) = gather(&[front, back]);
    assert_eq!(names(&list), ["OK", "beside it"]);
    assert_eq!(hidden, 1);
}

#[test]
fn a_known_z_order_decides_between_windows_behind_and_without_one_either_may_cover() {
    let front = Read {
        window: win(1, 900, 0, 50, 50, Some(9)),
        elements: vec![],
    };
    let low = || Read {
        window: win(2, 0, 0, 300, 300, Some(1)),
        elements: vec![el("push button", "low", 10, 10, 20, 20)],
    };
    let high = |z| Read {
        window: win(3, 0, 0, 100, 100, z),
        elements: vec![el("push button", "high", 50, 50, 20, 20)],
    };
    let (list, hidden) = gather(&[front.clone(), low(), high(Some(5))]);
    assert_eq!((names(&list), hidden), (vec!["high"], 1));
    // without a z order of its own, neither may be trusted to be on top where they overlap
    let (list, hidden) = gather(&[front, low(), high(None)]);
    assert_eq!((names(&list), hidden), (Vec::<&str>::new(), 2));
}

#[test]
fn a_window_the_desktop_says_is_above_the_one_in_front_covers_it() {
    let front = Read {
        window: win(1, 0, 0, 500, 500, Some(1)),
        elements: vec![el("push button", "under", 10, 10, 20, 20)],
    };
    let above = Read {
        window: win(2, 0, 0, 100, 100, Some(5)),
        elements: vec![],
    };
    assert_eq!(gather(&[front, above]).1, 1);
}

#[test]
fn elements_read_top_to_bottom_then_left_to_right_window_by_window() {
    let front = Read {
        window: win(1, 0, 0, 400, 400, None),
        elements: vec![
            el("push button", "second row", 10, 60, 20, 20),
            el("push button", "right", 200, 12, 20, 20),
            el("push button", "left, a little lower", 10, 15, 20, 20),
        ],
    };
    let other = Read {
        window: win(2, 500, 0, 400, 400, None),
        elements: vec![el("push button", "other window", 510, 0, 20, 20)],
    };
    let (list, _) = gather(&[front, other]);
    assert_eq!(
        names(&list),
        [
            "left, a little lower",
            "right",
            "second row",
            "other window"
        ]
    );
}

#[test]
fn only_the_elements_piled_in_one_place_are_dropped() {
    // GTK 4 on X11: each element its own size, all at the window's corner; two it did place are kept
    let mut list: Vec<Element> = (0..6)
        .map(|i| el("push button", &format!("b{i}"), 0, 0, 10 + i * 7, 9))
        .collect();
    list.push(el("push button", "placed", 40, 50, 20, 20));
    list.push(el("label", "also placed", 90, 50, 20, 20));
    assert_eq!(
        names(&unpiled(list.clone(), &piles(&list))),
        ["placed", "also placed"]
    );
}

#[test]
fn holders_stacked_in_one_corner_and_exact_repeats_are_not_a_pile() {
    // a browser: its frame and panels share the window's corner, a repeated element comes twice
    let list = vec![
        el("frame", "", 0, 0, 1000, 800),
        el("panel", "", 0, 0, 1000, 800),
        el("panel", "", 0, 0, 1000, 40),
        el("panel", "", 0, 0, 900, 40),
        el("push button", "Close", 0, 0, 30, 30),
        el("push button", "Close", 0, 0, 30, 30),
    ];
    assert_eq!(unpiled(list.clone(), &piles(&list)).len(), 5);
}

#[test]
fn the_window_in_front_and_what_the_model_is_told_of_come_first_under_the_cap() {
    let many = |w: i64, role: &str, n: usize| Read {
        window: win(w, i32::try_from(w).unwrap() * 2000, 0, 1000, 5000, None),
        elements: (0..n)
            .map(|i| {
                let x = i32::try_from(w).unwrap() * 2000;
                // a holder without words of its own is not told of
                let name = if role == "panel" {
                    String::new()
                } else {
                    format!("{w}-{i}")
                };
                el(role, &name, x, i32::try_from(i).unwrap() * 20, 10, 10)
            })
            .collect(),
    };
    let front = many(0, "panel", 100);
    let mut both = front;
    both.elements.extend(many(0, "push button", 100).elements);
    let (list, _) = gather(&[both, many(1, "push button", 100)]);
    assert_eq!(list.len(), MAX_ELEMENTS);
    // the front window's 100 buttons, then 50 of the other's; its unnamed panels did not fit
    assert!(list.iter().all(|e| e.role == "push button"));
    assert_eq!(
        list.iter().filter(|e| e.name.starts_with("0-")).count(),
        100
    );
}

prop_compose! {
    fn an_element()(x in 0..400i32, y in 0..400i32, w in 1..80i32, h in 1..40i32, named in any::<bool>())
        -> Element {
        el(if named { "push button" } else { "panel" }, if named { "b" } else { "" }, x, y, w, h)
    }
}

prop_compose! {
    fn a_window()(id in 0..1000i64, x in 0..400i32, y in 0..400i32, w in 1..400i32, h in 1..400i32,
        z in proptest::option::of(0..5i64), elements in proptest::collection::vec(an_element(), 0..80))
        -> Read {
        Read { window: win(id, x, y, w, h, z), elements }
    }
}

#[test]
fn interactive_controls_beat_static_labels_when_capping_at_max_elements() {
    let mut els = Vec::new();
    for i in 0..MAX_ELEMENTS {
        els.push(el("label", &format!("txt{i}"), 10, i as i32 * 2, 40, 10));
    }
    els.push(el("push button", "Submit", 200, 900, 80, 30));
    let (out, _) = gather(&[Read {
        window: win(1, 0, 0, 1280, 1000, Some(1)),
        elements: els,
    }]);
    assert_eq!(out.len(), MAX_ELEMENTS);
    assert!(out.iter().any(|e| e.name == "Submit"));
}

proptest! {
    // INV-screen-1
    #[test]
    fn every_numbered_element_is_one_no_window_maybe_above_it_covers_and_there_are_never_too_many(
        list in proptest::collection::vec(a_window(), 1..5)
    ) {
        let (out, hidden) = gather(&list);
        prop_assert!(out.len() <= MAX_ELEMENTS);
        let total: usize = list.iter().map(|r| r.elements.len()).sum();
        prop_assert!(out.len() + hidden <= total);
        // nothing of the window in front is covered without a z order that says so
        if total <= MAX_ELEMENTS && list.iter().all(|r| r.window.z.is_none()) {
            let mut seen = HashSet::new();
            let front: Vec<&Element> = list[0].elements.iter()
                .filter(|e| seen.insert((e.role.clone(), e.name.clone(), e.rect))).collect();
            prop_assert!(front.iter().all(|e| out.contains(e)));
        }
    }
}

#[test]
fn on_a_full_page_the_buttons_of_its_composer_are_kept_before_its_headings_and_blank_holders() {
    // 12-12 Proton: a mailbox's headings, sections and blank list items took the 150, the composer's 「Send」 came after
    let mut elements: Vec<Element> = (0..160)
        .map(|i| el("section", &format!("mail {i}"), 0, i * 10, 100, 9))
        .collect();
    elements.extend((0..60).map(|i| el("list item", "\u{fffc}", 200, i * 10, 100, 9)));
    elements.push(el("entry", "To", 400, 1300, 100, 20));
    elements.push(el("push button", "Send", 400, 1400, 60, 20));
    let (list, _) = gather(&[Read {
        window: win(1, 0, 0, 1000, 2000, None),
        elements,
    }]);
    assert_eq!(list.len(), MAX_ELEMENTS);
    assert!(names(&list).contains(&"Send"), "{:?}", names(&list));
    assert!(names(&list).contains(&"To"));
    // the rest is filled with what has text, in reading order; the blank list items get no place
    assert_eq!(list.iter().filter(|e| e.role == "section").count(), 148);
}

prop_compose! {
    fn a_page_element()(x in 0..400i32, y in 0..400i32, kind in 0..3u8) -> Element {
        match kind {
            0 => el("push button", "b", x, y, 10, 10),
            1 => el("heading", "h", x, y, 10, 10),
            _ => el("list item", "\u{fffc}", x, y, 10, 10),
        }
    }
}

proptest! {
    // INV-screen-1 (what is kept when there are too many)
    #[test]
    fn when_too_many_every_button_that_fits_is_kept_before_text_and_holders(
        elements in proptest::collection::vec(a_page_element(), 0..400)
    ) {
        let one = Read { window: win(1, 0, 0, 1000, 1000, None), elements };
        let (uncovered, _) = uncovered(std::slice::from_ref(&one), 0);
        let buttons = uncovered.iter().filter(|e| e.role == "push button").count();
        let (out, _) = gather(&[one]);
        prop_assert_eq!(out.iter().filter(|e| e.role == "push button").count(), buttons.min(MAX_ELEMENTS));
    }
}
