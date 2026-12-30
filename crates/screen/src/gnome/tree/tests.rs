use super::*;

const ALL: Rect = Rect {
    x: 0,
    y: 0,
    w: 10,
    h: 10,
};

#[test]
fn only_what_shows_is_gone_into_unless_a_name_is_looked_for() {
    let none = States::default();
    assert!(!goes_in(none, ALL, Want::Showing));
    assert!(goes_in(none, ALL, Want::Named("x")));
}

#[test]
fn a_place_is_moved_to_where_the_window_is() {
    let at = moved(ALL, (66, 32));
    assert_eq!((at.x, at.y, at.w, at.h), (66, 32, 10, 10));
}
