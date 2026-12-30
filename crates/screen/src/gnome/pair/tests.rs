//! The desktops here are like the ones GNOME 50 was seen to have (2026-12-30).

use proptest::prelude::*;
use zbus::zvariant::OwnedObjectPath;

use super::*;

fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}

fn top(key: &str, app: &str, title: &str, rect: Rect) -> Top {
    let path = OwnedObjectPath::try_from("/w").unwrap();
    Top {
        key: key.to_owned(),
        obj: (":1.5".to_owned(), path),
        app: app.to_owned(),
        pid: app.len() as u32,
        title: title.to_owned(),
        rect,
        active: false,
    }
}

fn actor(key: &str, rect: Rect) -> Actor {
    Actor {
        key: key.to_owned(),
        rect,
        shown: true,
        surfaces: vec![rect],
    }
}

fn active(mut t: Top) -> Top {
    t.active = true;
    t
}

#[test]
fn a_window_is_where_the_shell_shows_it_without_its_shadow() {
    let tops = [
        active(top("c", "Chromium", "Page", rect(0, 0, 1214, 768))),
        top("t", "Text", "Notes", rect(0, 0, 700, 520)),
    ];
    let actors = [
        actor("1", rect(298, 131, 750, 570)),
        actor("2", rect(66, 32, 1214, 768)),
    ];
    let got = pair(&tops, &actors, &Before::default());
    let of = |i: usize| got.iter().find(|p| p.top == i).unwrap();
    assert_eq!(
        (of(0).origin, of(0).sure, of(0).active),
        ((66, 32), true, true)
    );
    assert_eq!(
        (of(1).origin, of(1).sure, of(1).active),
        ((323, 156), true, false)
    );
    assert!(of(0).z > of(1).z);
}

#[test]
fn an_open_menu_belongs_to_the_window_it_is_over_and_a_closed_one_to_none() {
    let menu = active(top("m", "Chromium", "", rect(694, 68, 544, 736)));
    let closed = top("old", "Chromium", "", rect(99, 25, 1051, 218));
    let list = top("list", "Chromium", "", rect(100, 25, 900, 300));
    let tops = [
        top("a", "Chromium", "A", rect(0, 0, 1214, 768)),
        top("b", "Chromium", "B", rect(0, 0, 1214, 768)),
        menu,
        closed,
        list,
    ];
    let mut over = actor("2", rect(66, 32, 1214, 768));
    over.surfaces.push(rect(166, 57, 900, 300));
    let actors = [
        actor("1", rect(66, 32, 1214, 768)),
        over,
        actor("3", rect(760, 100, 544, 736)),
    ];
    let before = Before {
        pairs: HashMap::from([("b".to_owned(), "2".to_owned())]),
        front: None,
    };
    let got = pair(&tops, &actors, &before);
    assert_eq!(got.len(), 2, "a menu is no window: {got:?}");
    let b = got.iter().find(|p| p.top == 1).unwrap();
    assert!(b.active, "the keys are in its menu");
    assert_eq!(
        b.popups,
        [(2, rect(760, 100, 544, 736)), (4, rect(166, 57, 900, 300))]
    );
    assert!(
        got.iter()
            .all(|p| p.top == 1 || (!p.active && p.popups.is_empty()))
    );
}

#[test]
fn a_window_put_away_is_said_to_be_and_one_without_a_picture_is_left_out() {
    let tops = [
        top("a", "Chromium", "A", rect(0, 0, 1214, 768)),
        top("o", "orca", "Screen reader", rect(0, 0, 500, 300)),
    ];
    let mut away = actor("1", rect(66, 32, 1214, 768));
    away.shown = false;
    let got = pair(&tops, &[away], &Before::default());
    assert_eq!(got.len(), 1);
    assert!(!got[0].shown && !got[0].active);
}

/// A desktop: each window its size (one of a few, so that some are alike), its place and its shadow, the highest last.
fn desktop() -> impl Strategy<Value = Vec<(usize, i32, i32, i32)>> {
    let one = (0usize..4, 0i32..3, 0i32..3, prop_oneof![Just(0), Just(25)]);
    proptest::collection::vec(one, 1..7)
}

const SIZES: [(i32, i32); 4] = [(1214, 768), (700, 520), (750, 570), (300, 230)];

/// Any number a program may answer with, the ones of a window that was never drawn among them.
fn any_rect() -> impl Strategy<Value = Rect> {
    let n = || prop_oneof![Just(i32::MIN), Just(i32::MAX), Just(0), -2000i32..2000];
    (n(), n(), n(), n()).prop_map(|(x, y, w, h)| rect(x, y, w, h))
}

proptest! {
    #[test]
    fn whatever_places_are_told_a_window_is_on_a_screen_or_left_out(
        tops in proptest::collection::vec((any_rect(), any::<bool>()), 0..5),
        pictures in proptest::collection::vec(any_rect(), 0..5),
    ) {
        let tops: Vec<Top> = tops
            .into_iter()
            .enumerate()
            .map(|(i, (r, menu))| top(&format!("w{i}"), "Any", if menu { "" } else { "t" }, r))
            .collect();
        let actors: Vec<Actor> = pictures.into_iter().enumerate().map(|(i, r)| actor(&format!("a{i}"), r)).collect();
        for p in pair(&tops, &actors, &Before::default()) {
            prop_assert!(p.rect.w > 0 && p.rect.h > 0 && p.rect.x.abs() < 1 << 21, "{p:?}");
        }
    }

    // INV-screen-13
    #[test]
    fn a_place_that_is_said_to_be_sure_is_the_true_one(
        windows in desktop(),
        raised in proptest::collection::vec(0usize..7, 1..8),
    ) {
        let shape = |i: usize| {
            let (size, x, y, shadow) = windows[i];
            let (w, h) = SIZES[size];
            (rect(60 + x * 40, 30 + y * 40, w, h), shadow)
        };
        let mut order: Vec<usize> = (0..windows.len()).collect();
        let mut before = Before::default();
        for r in raised {
            let up = r % windows.len();
            order.retain(|i| *i != up);
            order.push(up);
            let tops: Vec<Top> = (0..windows.len())
                .map(|i| {
                    let (at, _) = shape(i);
                    let mut t = top(&format!("w{i}"), "Any", &format!("t{i}"), rect(0, 0, at.w, at.h));
                    t.active = i == up;
                    t
                })
                .collect();
            let actors: Vec<Actor> = order
                .iter()
                .map(|&i| {
                    let (at, s) = shape(i);
                    actor(&format!("a{i}"), rect(at.x - s, at.y - s, at.w + 2 * s, at.h + 2 * s))
                })
                .collect();
            // a window alike the one in front in size and shadow is all the picture can be mistaken for
            let got = pair(&tops, &actors, &before);
            let mut used = HashSet::new();
            for p in &got {
                prop_assert!(used.insert(p.actor.clone()), "one picture for two windows");
                if p.sure {
                    prop_assert_eq!(p.rect, shape(p.top).0, "window {} of {:?}", p.top, windows);
                }
            }
            let front = got.iter().find(|p| p.active).map(|p| p.top);
            prop_assert_eq!(front, Some(up));
            before.pairs = got.iter().filter(|p| p.known).map(|p| (tops[p.top].key.clone(), p.actor.clone())).collect();
        }
    }
}
