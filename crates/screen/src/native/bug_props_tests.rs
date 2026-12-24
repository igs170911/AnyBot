//! Property tests for the fixed window-picking bug (#689).

use super::{App, elements_of, pick_window};
use proptest::prelude::*;
use serde_json::json;

proptest! {
    // bug: 9c249666
    #[test]
    fn the_exact_title_wins_then_a_containing_one_and_z_order_only_breaks_ties(
        titles in proptest::collection::vec("[ab]{0,4}", 1..7),
        zs in proptest::collection::vec(0i64..50, 7),
        wanted in "[ab]{1,3}",
    ) {
        let windows: Vec<_> = titles.iter().enumerate().map(|(i, t)| json!({
            "app_name": "chromium", "title": t, "pid": 7, "window_id": i as i64, "z_index": zs[i],
            "is_on_screen": true,
        })).collect();
        let front = App { program: "chromium".to_owned(), title: wanted.clone() };
        let got = pick_window(&json!({ "windows": windows }), &front).map(|(_, id)| id as usize);
        let best = |pool: Vec<usize>| pool.into_iter().max_by_key(|&i| (zs[i], i));
        let exact: Vec<usize> = (0..titles.len()).filter(|&i| titles[i] == wanted).collect();
        let part: Vec<usize> = (0..titles.len()).filter(|&i| titles[i].contains(&wanted)).collect();
        let want = if !exact.is_empty() {
            exact
        } else if !part.is_empty() {
            part
        } else {
            (0..titles.len()).collect()
        };
        let got = got.expect("some window is named");
        // ties on z may resolve either way: compare the (rank) of the pick, not the index
        let top = best(want.clone()).map(|i| zs[i]);
        prop_assert!(want.contains(&got), "picked {got} outside {want:?}");
        prop_assert_eq!(Some(zs[got]), top);
    }
}

proptest! {
    // bug: 8bdc5853
    #[test]
    fn a_program_that_piles_its_elements_in_one_corner_lists_none_of_those_and_keeps_the_rest(
        places in prop_oneof![
            proptest::collection::vec((0i32..2, 0i32..1), 0..12),
            proptest::collection::vec((0i32..6, 0i32..6), 0..12),
        ],
        label in "[ab]{0,2}",
    ) {
        let els: Vec<_> = places.iter().enumerate().map(|(i, (x, y))| json!({
            "role": "push_button", "label": label,
            "frame": { "x": x * 10, "y": y * 10, "w": 5 + i as i32, "h": 5 },
        })).collect();
        let read = elements_of(&json!({ "elements": els }), "gtk", (1000, 1000));
        let keys: std::collections::HashSet<_> = read.iter().map(|e| e.key.clone()).collect();
        prop_assert_eq!(keys.len(), read.len(), "keys must be unique even for same-named elements");
        // #698: only the elements of a place holding five or more (each its own size) are dropped, not the whole list
        let here = |p: &(i32, i32)| places.iter().filter(|q| *q == p).count();
        let kept = places.iter().filter(|p| here(p) < 5).count();
        let piled = crate::gather::piles(&read);
        prop_assert_eq!(crate::gather::unpiled(read, &piled).len(), kept);
    }
}
