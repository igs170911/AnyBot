//! Property tests for the fixed window-picking bug (#689).

use super::{App, pick_window};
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
