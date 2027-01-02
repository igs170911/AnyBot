//! Tests of what may still stand in a box nobody can read.

use proptest::prelude::*;

use super::*;
use crate::keys::parse_combo;

fn press(u: &mut Unread, combo: &str) {
    u.pressed(parse_combo(combo).unwrap());
}

#[test]
fn the_ways_to_send_are_told_by_the_key_and_the_text() {
    for (key, way) in [
        ("ctrl+Enter", Some(Way::Send)),
        ("cmd+Return", Some(Way::Send)),
        ("Return", Some(Way::Enter)),
        ("shift+Return", Some(Way::Enter)),
        ("space", Some(Way::Enter)),
        ("ctrl+l", None),
        ("a", None),
    ] {
        assert_eq!(Way::of_key(key), way, "{key}");
    }
    assert_eq!(Way::of_text("a b"), None);
    assert_eq!(Way::of_text("a b\n"), Some(Way::Send));
    assert_eq!(Way::of_text("a\nb"), Some(Way::Lines));
}

// INV-post-3
#[test]
fn a_draft_is_gone_only_with_its_page_or_when_the_box_was_emptied() {
    let draft = || {
        let mut u = Unread::default();
        u.put("一樣");
        u
    };
    let gone: [&[&str]; 5] = [
        &["ctrl+a", "Delete"],
        &["ctrl+a", "BackSpace"],
        &["ctrl+a", "ctrl+x"],
        &["alt+Left"],
        &["ctrl+l", "Return"],
    ];
    for keys in gone {
        let mut u = draft();
        keys.iter().for_each(|k| press(&mut u, k));
        assert!(!u.may_send(Way::Press), "{keys:?}");
    }
    let kept: [&[&str]; 9] = [
        &["BackSpace"],
        &["ctrl+a"],
        &["ctrl+a", "ctrl+c", "Delete"],
        &["ctrl+z"],
        &["alt+Tab"],
        // another tab, a search in the page: the words still stand where they were
        &["ctrl+t", "Return"],
        &["ctrl+f", "Return"],
        &["ctrl+l", "Escape", "Return"],
        &["ctrl+w"],
    ];
    for keys in kept {
        let mut u = draft();
        keys.iter().for_each(|k| press(&mut u, k));
        assert!(u.may_send(Way::Press), "{keys:?}");
    }
}

// INV-post-3
#[test]
fn only_the_address_bar_takes_a_line_end() {
    let mut u = Unread::default();
    assert!(u.may_send(Way::Send) && u.may_send(Way::Lines));
    assert!(!u.may_send(Way::Press) && !u.may_send(Way::Enter));
    press(&mut u, "ctrl+l");
    assert!(!u.may_send(Way::Send) && u.may_send(Way::Lines));
    u.put("threads.com/@a\n");
    assert_eq!(u, Unread::default());
    // the focus went back to the page
    press(&mut u, "ctrl+l");
    u.clicked(false);
    assert!(u.may_send(Way::Send));
}

#[derive(Debug, Clone)]
enum Did {
    Type(&'static str),
    Press(&'static str),
    Click,
}

fn did() -> impl Strategy<Value = Did> {
    prop_oneof![
        prop::sample::select(vec!["hi", "a.com\n"]).prop_map(Did::Type),
        prop::sample::select(vec![
            "ctrl+l", "ctrl+a", "Delete", "Return", "Escape", "Down"
        ])
        .prop_map(Did::Press),
        Just(Did::Click),
    ]
}

proptest! {
    // INV-post-3: one page and its box, as they really are: words left in the box are never taken for gone
    #[test]
    fn words_that_are_still_in_the_box_are_always_known(all in prop::collection::vec(did(), 0..24)) {
        let mut u = Unread::default();
        // the words in the page's box, whether the focus is in the address bar, everything is selected there
        let (mut words, mut bar, mut all_of_it) = (false, false, false);
        for one in all {
            match one {
                Did::Type(t) => {
                    u.put(t);
                    match (bar, t.ends_with('\n')) {
                        (true, true) => (words, bar) = (false, false),
                        (true, false) => {}
                        (false, _) => words = true,
                    }
                    all_of_it = false;
                }
                Did::Press(k) => {
                    press(&mut u, k);
                    match k {
                        "ctrl+l" => bar = true,
                        "Escape" => bar = false,
                        "Return" if bar => (words, bar) = (false, false),
                        "Delete" if all_of_it && !bar => words = false,
                        _ => {}
                    }
                    all_of_it = k == "ctrl+a";
                }
                Did::Click => {
                    u.clicked(false);
                    (bar, all_of_it) = (false, false);
                }
            }
            prop_assert!(!words || u.may_send(Way::Press));
        }
    }
}
