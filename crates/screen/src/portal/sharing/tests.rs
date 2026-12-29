//! The button is found in a tree like the one GNOME 50 publishes (read from a real one on 2026-12-29).

use zbus::zvariant::OwnedObjectPath;

use super::*;
use crate::portal::{drag_ops, held, peer};

const MENU: u32 = 33;
const PANEL: u32 = 39;
const HIDDEN: (i32, i32, i32, i32) = (i32::MIN, i32::MIN, i32::MIN, i32::MIN);

struct Thing {
    name: &'static str,
    role: u32,
    kids: Vec<&'static str>,
}

#[zbus::interface(name = "org.a11y.atspi.Accessible")]
impl Thing {
    #[zbus(property)]
    fn name(&self) -> String {
        self.name.to_owned()
    }
    fn get_role(&self) -> u32 {
        self.role
    }
    fn get_children(&self) -> Vec<(String, OwnedObjectPath)> {
        let to = |p: &&str| (":1.7".to_owned(), OwnedObjectPath::try_from(*p).unwrap());
        self.kids.iter().map(to).collect()
    }
}

struct Place((i32, i32, i32, i32));

#[zbus::interface(name = "org.a11y.atspi.Component")]
impl Place {
    fn get_extents(&self, _kind: u32) -> ((i32, i32, i32, i32),) {
        (self.0,)
    }
}

type Row = (
    &'static str,
    &'static str,
    u32,
    (i32, i32, i32, i32),
    &'static [&'static str],
);

/// What is on the desktop; `clock` is where the button that stops a recording is.
fn rows(clock: (i32, i32, i32, i32)) -> [Row; 19] {
    let bar = (0, 0, 1280, 32);
    [
        (
            "/org/a11y/atspi/accessible/root",
            "main",
            PANEL,
            HIDDEN,
            &["/orca", "/shell"],
        ),
        ("/orca", "orca", PANEL, HIDDEN, &[]),
        ("/shell", "gnome-shell", PANEL, HIDDEN, &["/stage"]),
        // the stage tells a wrong place, as the real one does
        ("/stage", "Main stage", PANEL, (0, 54, 87, 55), &["/group"]),
        (
            "/group",
            "",
            PANEL,
            (0, 0, 1280, 800),
            &["/windows", "/top"],
        ),
        ("/windows", "", PANEL, (0, 32, 1280, 768), &[]),
        ("/top", "", PANEL, bar, &["/right"]),
        (
            "/right",
            "",
            PANEL,
            (900, 0, 380, 32),
            &["/record", "/stop", "/system"],
        ),
        ("/record", "停止螢幕錄影", BUTTON, clock, &["/record/box"]),
        (
            "/record/box",
            "",
            PANEL,
            clock,
            &["/record/time", "/record/picture"],
        ),
        ("/record/time", "0:07", LABEL, clock, &[]),
        ("/record/picture", "", PANEL, clock, &[]),
        (
            "/stop",
            "停止螢幕分享",
            BUTTON,
            (1054, 0, 62, 32),
            &["/stop/box"],
        ),
        (
            "/stop/box",
            "",
            PANEL,
            (1066, 0, 38, 32),
            &["/stop/one", "/stop/two"],
        ),
        ("/stop/one", "", PANEL, (1066, 0, 16, 32), &[]),
        ("/stop/two", "", PANEL, (1088, 0, 16, 32), &[]),
        (
            "/system",
            "系統",
            MENU,
            (1176, 0, 104, 32),
            &["/system/box"],
        ),
        (
            "/system/box",
            "",
            PANEL,
            (1176, 0, 104, 32),
            &["/system/one"],
        ),
        ("/system/one", "", PANEL, (1180, 0, 16, 32), &[]),
    ]
}

/// The top bar of a desktop where the screen is shared, and recorded when `recording`.
async fn bar(recording: bool) -> peer::Pair {
    let clock = if recording { (992, 0, 62, 32) } else { HIDDEN };
    let pair = peer::pair().await;
    for (path, name, role, place, kids) in rows(clock) {
        let kids = kids.to_vec();
        let served = pair.served.object_server();
        served.at(path, Thing { name, role, kids }).await.unwrap();
        served.at(path, Place(place)).await.unwrap();
    }
    pair
}

// INV-live-13
#[tokio::test]
async fn exactly_the_place_of_the_stop_sharing_button_is_it() {
    for recording in [false, true] {
        let desk = bar(recording).await;
        for x in (900..1280).step_by(3).chain([1053, 1054, 1115, 1116]) {
            for y in [0, 16, 31, 32, 40] {
                let inside = (1054..1116).contains(&x) && y < 32;
                assert_eq!(on_stop(&desk.asks, (x, y)).await, Some(inside), "{x},{y}");
            }
        }
    }
}

#[tokio::test]
async fn a_desktop_that_does_not_tell_is_not_held_up_and_below_the_bar_nothing_is_asked() {
    let silent = peer::pair().await;
    let asked = std::time::Instant::now();
    assert!(!is_stop(&silent.asks, (1080, BAR)).await);
    assert!(asked.elapsed() < BUDGET / 2);
    assert!(!is_stop(&silent.asks, (1080, 16)).await);
    assert!(asked.elapsed() < BUDGET * 3);
}

#[test]
fn a_press_is_where_the_pointer_was_put_before_it() {
    let press = vec![Op::Move(5.0, 6.0), Op::Wait(8), Op::Button(0x110, true)];
    assert_eq!(pressed_at(&press), Some((5.0, 6.0)));
    let mut with_keys = vec![Op::Move(1.0, 2.0)];
    with_keys.extend(held(crate::keys::CTRL, vec![Op::Button(0x111, true)]));
    assert_eq!(pressed_at(&with_keys), Some((1.0, 2.0)));
    // a drag presses where it starts, and only passes over the rest
    assert_eq!(
        pressed_at(&drag_ops((10.0, 90.0), (1080.0, 16.0))),
        Some((10.0, 90.0))
    );
    assert_eq!(
        pressed_at(&[Op::Move(1.0, 2.0), Op::Button(0x110, false)]),
        None
    );
    assert_eq!(pressed_at(&[Op::Move(1.0, 2.0), Op::Scroll(1)]), None);
}
