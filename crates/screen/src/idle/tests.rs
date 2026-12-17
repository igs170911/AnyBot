//! Tests of which actions are judged by their effect and when two actions are the same one.

use super::*;
use proptest::prelude::*;
use serde_json::json;

#[test]
fn actions_that_should_show_something_are_judged_and_the_quiet_ones_are_not() {
    for a in [
        json!({"action": "click", "id": 1}),
        json!({"action": "type", "text": "a"}),
        json!({"action": "scroll"}),
        json!({"action": "open_app", "app": "x"}),
        json!({"action": "key", "key": "Enter"}),
        json!({"action": "key", "key": "ctrl+s"}),
        json!({"action": "key", "key": "ctrl+v"}),
        json!({"action": "key", "key": "F5"}),
    ] {
        assert!(judged(&a), "{a}");
    }
    for a in [
        json!({"action": "hover", "id": 1}),
        json!({"action": "long_press", "id": 1}),
        json!({"action": "drag", "x": 1, "y": 1}),
        json!({"action": "menu"}),
        json!({"action": "wait"}),
        json!({"action": "screenshot"}),
        json!({"action": "key", "key": "ctrl+c"}),
        json!({"action": "key", "key": "Ctrl+Insert"}),
        json!({"action": "key", "key": "cmd+a"}),
        json!({"action": "key", "key": "Tab"}),
        json!({"action": "key", "key": "Escape"}),
        json!({"action": "key", "key": "shift+Down"}),
        json!({"action": "key", "key": "ctrl"}),
        json!({"action": "key"}),
    ] {
        assert!(!judged(&a), "{a}");
    }
}

#[test]
fn the_same_click_is_the_same_within_a_few_pixels_and_nothing_else_is() {
    let at = |x: i64, y: i64| Sig::of(&json!({"action": "click", "x": x, "y": y}));
    assert!(at(100, 100).same(&at(105, 94)));
    assert!(!at(100, 100).same(&at(110, 100)));
    let t = |s: &str| Sig::of(&json!({"action": "type", "id": 3, "text": s}));
    assert!(t("a").same(&t("a")));
    assert!(!t("a").same(&t("b")));
    assert!(!t("a").same(&Sig::of(&json!({"action": "type", "id": 4, "text": "a"}))));
    // a batch step's `expect` is not part of what is done
    let e = Sig::of(&json!({"action": "click", "id": 1, "expect": "Done"}));
    assert!(e.same(&Sig::of(&json!({"action": "click", "id": 1}))));
    assert!(!at(1, 1).same(&Sig::of(&json!({"action": "click", "id": 1}))));
}

proptest! {
    // INV-screen-5
    #[test]
    fn two_clicks_are_the_same_exactly_when_their_points_are_near(
        (x, y, dx, dy) in (0i64..2000, 0i64..2000, -30i64..30, -30i64..30),
    ) {
        let a = Sig::of(&json!({"action": "click", "x": x, "y": y}));
        let b = Sig::of(&json!({"action": "click", "x": x + dx, "y": y + dy}));
        prop_assert_eq!(a.same(&b), dx.abs() <= NEAR && dy.abs() <= NEAR);
        prop_assert!(a.same(&a));
        prop_assert_eq!(a.same(&b), b.same(&a));
    }
}
