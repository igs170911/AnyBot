//! Tests of where an action points: whether a kept look still holds for it.

use super::*;
use crate::backend::{Element, Rect, Shot};
use crate::frame::Frame;
use crate::table::Numbered;

fn shot() -> Shot {
    Shot {
        frame: Frame::new(200, 100, [255; 4]),
        elements: Vec::new(),
        front: crate::backend::App::default(),
    }
}

fn button() -> Numbered {
    Numbered {
        n: 1,
        el: Element {
            role: "button".into(),
            rect: Rect {
                x: 10,
                y: 10,
                w: 40,
                h: 20,
            },
            ..Element::default()
        },
    }
}

// FR-scr-12
#[test]
fn a_kept_look_holds_for_an_element_only_while_its_box_looks_the_same() {
    let kept = shot();
    let hit = Hit {
        el: Some(button()),
        at: (30, 20),
        shown: (30, 20),
    };
    let mut now = kept.frame.clone();
    // something changed elsewhere on the screen: the button is still the button
    now.fill(
        Rect {
            x: 120,
            y: 10,
            w: 50,
            h: 50,
        },
        [0, 0, 0, 255],
    );
    assert!(unchanged(&kept, &now, &hit));
    // a dialog over the button: the number is read again
    now.fill(
        Rect {
            x: 0,
            y: 0,
            w: 60,
            h: 60,
        },
        [0, 0, 0, 255],
    );
    assert!(!unchanged(&kept, &now, &hit));
    // a bare point: a small square around it counts
    let point = Hit {
        el: None,
        at: (140, 30),
        shown: (140, 30),
    };
    assert!(!unchanged(&kept, &now, &point));
    assert!(unchanged(&kept, &kept.frame, &point));
}

#[test]
fn where_an_action_lands_is_told_by_name_and_number_or_by_the_point() {
    let mut named = button();
    named.el.name = "Save".into();
    let hit = |el| Hit {
        el,
        at: (45, 30),
        shown: (30, 20),
    };
    let said = hit(Some(named)).describe();
    assert!(said.contains("Save") && said.contains("[1]"), "{said}");
    assert_eq!(hit(Some(button())).describe(), "[1]");
    let mut pane = button();
    pane.el.role = "split pane".into();
    assert_eq!(hit(Some(pane)).describe(), "(30, 20)");
    assert_eq!(hit(None).describe(), "(30, 20)");
}

#[test]
fn pick_falls_back_to_point_when_name_is_missing_or_ambiguous() {
    let mut s = shot();
    let f1 = Element {
        key: "f1".into(),
        role: "menu".into(),
        name: "File".into(),
        rect: Rect {
            x: 10,
            y: 10,
            w: 40,
            h: 20,
        },
        ..Element::default()
    };
    let f2 = Element {
        key: "f2".into(),
        role: "menu".into(),
        name: "File".into(),
        rect: Rect {
            x: 100,
            y: 10,
            w: 40,
            h: 20,
        },
        ..Element::default()
    };
    s.elements = vec![f1, f2];
    let mut table = crate::table::Table::default();
    let delta = table.update(&s);
    let seen = crate::screen::Seen {
        shot: s,
        delta,
        view: table.view().clone(),
        scale: 1.0,
        captcha: None,
    };
    // missing name with (x, y) falls back to the coordinates
    let h1 = target::pick(
        &seen,
        1.0,
        &serde_json::json!({ "name": "a.txt", "x": 150, "y": 60 }),
        "",
    )
    .unwrap_or_else(|e| unreachable!("{e}"));
    assert_eq!(h1.shown, (150, 60));
    // ambiguous name with (x, y) disambiguates via the coordinates
    let h2 = target::pick(
        &seen,
        1.0,
        &serde_json::json!({ "name": "File", "x": 20, "y": 15 }),
        "",
    )
    .unwrap_or_else(|e| unreachable!("{e}"));
    assert_eq!(h2.el.as_ref().map(|e| e.el.key.as_str()), Some("f1"));
    // missing name without (x, y) still fails
    assert!(target::pick(&seen, 1.0, &serde_json::json!({ "name": "a.txt" }), "").is_err());
}

#[test]
fn popup_covering_detects_autofill_dropdown_over_target_field() {
    let mut s = shot();
    let field = Element {
        key: "field".into(),
        role: "entry".into(),
        name: "主旨".into(),
        rect: Rect {
            x: 100,
            y: 100,
            w: 200,
            h: 30,
        },
        app: "chrome".into(),
        ..Element::default()
    };
    let autofill = Element {
        key: "popup".into(),
        role: "panel".into(),
        name: "Autofill".into(),
        rect: Rect {
            x: 100,
            y: 90,
            w: 220,
            h: 80,
        },
        app: "chrome".into(),
        ..Element::default()
    };
    s.elements = vec![field.clone(), autofill];
    let mut seen = Seen {
        shot: s,
        delta: crate::table::Delta::default(),
        view: crate::table::View::default(),
        scale: 1.0,
        captcha: None,
    };
    let hit = Hit {
        at: field.rect.center(),
        shown: field.rect.center(),
        el: Some(Numbered { n: 2, el: field }),
    };
    assert!(popup_covering(&seen, &hit));

    // other popup/menu roles and autocomplete names are also detected
    for (role, name) in [
        ("text", "Email autocomplete"),
        ("popup menu", "Options"),
        ("menu", "Edit"),
        ("menu item", "Copy"),
        ("list box", "Suggestions"),
    ] {
        seen.shot.elements[1].role = role.into();
        seen.shot.elements[1].name = name.into();
        assert!(popup_covering(&seen, &hit), "{role}/{name}");
    }

    // when popup is elsewhere, it does not cover the target
    seen.shot.elements[1].rect.y = 400;
    assert!(!popup_covering(&seen, &hit));
}

#[test]
fn missing_name_error_lists_visible_elements() {
    let mut s = shot();
    s.elements = vec![Element {
        key: "b1".into(),
        role: "push button".into(),
        name: "Submit".into(),
        rect: Rect {
            x: 10,
            y: 10,
            w: 80,
            h: 30,
        },
        ..Element::default()
    }];
    let mut table = crate::table::Table::default();
    let delta = table.update(&s);
    let seen = crate::screen::Seen {
        shot: s,
        delta,
        view: table.view().clone(),
        scale: 1.0,
        captcha: None,
    };
    let err = target::pick(&seen, 1.0, &serde_json::json!({ "name": "Missing" }), "")
        .err()
        .unwrap_or_default();
    assert!(err.contains("[1]Submit"), "got: {err}");
}
