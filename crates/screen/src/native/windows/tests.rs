use proptest::prelude::*;
use serde_json::json;

use super::{beyond_in, listed};
use crate::backend::Rect;
use crate::native::elements_of;

const WINDOW: Rect = Rect {
    x: 0,
    y: 0,
    w: 1000,
    h: 800,
};

proptest! {
    // INV-screen-1: what the driver says is out of sight gets no number wherever its place falls, and is told as
    // beyond; everything else is the other way round (a page scrolled its 「B5」 under the browser's tabs, and a click
    // on it closed the tab)
    #[test]
    fn an_element_out_of_its_pages_sight_is_never_one_to_press(
        places in proptest::collection::vec((-900i32..1700, any::<bool>()), 1..20),
    ) {
        let list: Vec<_> = places.iter().enumerate().map(|(i, (y, off))| {
            let mut e = json!({"role": "push button", "label": format!("B{i}"), "enabled": true,
                "frame": {"x": 10, "y": y, "w": 40, "h": 20}});
            if *off {
                e["description"] = json!("off-screen: scroll it into view before a pixel action");
            }
            e
        }).collect();
        let state = json!({"elements": list});
        let pressed: Vec<String> = elements_of(&state, "web", (1000, 800)).into_iter().map(|e| e.name).collect();
        let beyond: Vec<String> = beyond_in(&state, WINDOW, "b").into_iter().map(|e| e.name).collect();
        for (i, (y, off)) in places.iter().enumerate() {
            let name = format!("B{i}");
            prop_assert_eq!(pressed.contains(&name), !off && *y < 800 && y + 20 > 0);
            prop_assert_eq!(beyond.contains(&name), *off);
        }
    }
}

#[test]
fn windows_are_told_front_first_and_the_ones_put_away_last() {
    let w = |id: i64, app: &str, title: &str, shown: bool, z: i64| json!({"pid": id, "window_id": id, "app_name": app, "title": title, "is_on_screen": shown, "z_index": z});
    let list = json!({"windows": [
        w(1, "pad", "a.txt", false, 9),
        w(2, "web", "Page", true, 1),
        w(3, "calc", "Calculator", true, 5),
        w(4, "helper", "", false, 7),
    ]});
    let got = listed(&list, Some((2, 2)));
    let ids: Vec<(i64, bool, bool)> = got.iter().map(|w| (w.id, w.active, w.away)).collect();
    assert_eq!(ids, [(2, true, false), (3, false, false), (1, false, true)]);
    assert!(listed(&json!({}), None).is_empty());
}
