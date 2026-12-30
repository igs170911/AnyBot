use proptest::prelude::*;

use super::*;
use crate::backend::Rect;

fn el(role: &str, name: &str, w: i32) -> Element {
    Element {
        role: role.into(),
        name: name.into(),
        rect: Rect {
            x: 0,
            y: 0,
            w,
            h: 20,
        },
        ..Element::default()
    }
}

fn field(role: &str, name: &str, w: i32, value: &str) -> Field {
    Field {
        role: role.into(),
        name: name.into(),
        size: (w, 20),
        value: value.into(),
    }
}

#[test]
fn the_address_bar_gets_its_address_and_a_button_nothing() {
    let mut list = vec![
        el("push button", "Reload", 30),
        el("entry", "Address and search bar", 1171),
    ];
    let fields = vec![field(
        "entry",
        "Address and search bar",
        1171,
        "example.com/a",
    )];
    fill(&mut list, &fields);
    assert_eq!(list[0].value, "");
    assert_eq!(list[1].value, "example.com/a");
}

#[test]
fn fields_of_the_same_name_go_by_size_then_by_order() {
    let mut list = vec![
        el("entry", "", 100),
        el("entry", "", 200),
        el("entry", "", 300),
    ];
    let fields = vec![
        field("entry", "", 200, "two"),
        field("entry", "", 999, "first of the rest"),
        field("entry", "", 100, "one"),
    ];
    fill(&mut list, &fields);
    let got: Vec<&str> = list.iter().map(|e| e.value.as_str()).collect();
    // the third has no field of its size and the third in order is taken: nothing rather than a wrong text
    assert_eq!(got, ["one", "two", ""]);
    let mut list = vec![el("entry", "", 1), el("entry", "", 2)];
    fill(
        &mut list,
        &[field("entry", "", 7, "a"), field("entry", "", 8, "b")],
    );
    assert_eq!((list[0].value.as_str(), list[1].value.as_str()), ("a", "b"));
}

#[test]
fn a_password_is_never_filled_in_and_a_value_the_driver_read_stays() {
    let mut list = vec![
        el("password text", "Password", 100),
        el("entry", "Kept", 100),
    ];
    list[1].value = "from the driver".into();
    let fields = vec![
        field("password text", "Password", 100, "hunter2"),
        field("entry", "Kept", 100, "other"),
    ];
    fill(&mut list, &fields);
    assert_eq!(list[0].value, "");
    assert_eq!(list[1].value, "from the driver");
}

#[test]
fn a_long_value_keeps_its_start_and_end_on_one_line() {
    let long = format!("start\n{}END", "x".repeat(2000));
    let s = shorten(&long);
    assert!(s.starts_with("start x") && s.ends_with("END") && s.contains(" … "));
    assert!(s.chars().count() < 600);
    assert_eq!(shorten("  short\tone "), "short one");
}

proptest! {
    #[test]
    fn a_value_is_only_ever_one_a_field_of_the_same_role_and_name_holds(
        roles in proptest::collection::vec(0..3usize, 0..12),
        froles in proptest::collection::vec((0..3usize, 0..4i32), 0..12),
    ) {
        let r = ["entry", "password text", "push button"];
        let mut list: Vec<Element> = roles.iter().map(|&i| el(r[i], "n", 10)).collect();
        let fields: Vec<Field> = froles
            .iter()
            .enumerate()
            .map(|(k, &(i, w))| field(r[i], "n", w, &format!("v{k}")))
            .collect();
        fill(&mut list, &fields);
        let mut seen = std::collections::HashSet::new();
        for e in &list {
            if e.value.is_empty() {
                continue;
            }
            prop_assert!(readable(&e.role));
            prop_assert!(fields.iter().any(|f| f.role == e.role && f.value == e.value));
            // one field's text goes to one element only
            prop_assert!(seen.insert(e.value.clone()));
        }
    }
}

// INV-post-2: the reply box of Threads told only marks, so nobody could see what was in it
#[test]
fn a_rich_text_is_read_to_the_words_of_its_paragraphs_and_links() {
    let words = |w: &[&str]| w.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        put_in("\u{fffc}\u{fffc}", &words(&["第一行", "第二行"])),
        "第一行\n第二行"
    );
    assert_eq!(
        put_in("看\u{fffc}好用", &words(&["https://a.tw/b"])),
        "看https://a.tw/b好用"
    );
    assert_eq!(put_in("\u{fffc}\u{fffc}", &words(&["一"])), "一\n\u{fffc}");
    let roles = words(&["static", "link", "static"]);
    assert_eq!(things(&roles, 1), Some(vec![1]));
    assert_eq!(things(&roles, 3), Some(vec![0, 1, 2]));
    assert_eq!(things(&roles, 2), None);
}

#[test]
fn a_long_text_is_kept_whole_beside_what_is_shown_of_it() {
    let long = "字".repeat(700);
    let mut list = vec![el("entry", "回覆", 300)];
    fill(&mut list, &[field("entry", "回覆", 300, &long)]);
    assert!(list[0].value.contains('…') && list[0].value.chars().count() < 700);
    assert_eq!(list[0].text(), long);
    let mut list = vec![el("entry", "回覆", 300)];
    fill(&mut list, &[field("entry", "回覆", 300, "短\n的")]);
    assert_eq!((list[0].whole.as_str(), list[0].text()), ("", "短 的"));
}
