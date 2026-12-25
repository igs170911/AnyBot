//! Tests of turning the person's inputs into steps.

use serde_json::json;

use super::*;

fn spot(name: &str) -> Spot {
    Spot {
        name: name.into(),
        ..Spot::default()
    }
}

fn entry() -> Entry {
    Entry::new(On::Browser)
}

#[test]
fn the_toolbar_and_the_mouse_are_told_apart() {
    let mut e = entry();
    note(
        &mut e,
        &json!({"type": "nav", "op": "go", "url": "a.example"}),
        Before::Toolbar,
    );
    note(
        &mut e,
        &json!({"type": "tab", "op": "close", "id": "1"}),
        Before::Toolbar,
    );
    note(
        &mut e,
        &json!({"type": "tab", "op": "switch", "id": "2"}),
        Before::Toolbar,
    );
    note(
        &mut e,
        &json!({"type": "nav", "op": "back"}),
        Before::Toolbar,
    );
    let down = json!({"type": "down", "x": 5, "y": 5, "button": "right", "count": 1});
    note(&mut e, &down, Before::Pressed(spot("file")));
    let enter = json!({"type": "key", "key": "Enter", "mods": ["ctrl"]});
    note(&mut e, &enter, Before::Keyboard(spot("")));
    let got: Vec<_> = e
        .show
        .steps()
        .iter()
        .map(|s| (s.act.as_str(), s.name.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("open", "a.example"),
            ("close_tab", ""),
            ("tab", ""),
            ("back", ""),
            ("right_click", "file"),
            ("key", "ctrl+Enter"),
        ]
    );
}

#[test]
fn a_button_that_comes_up_far_away_ends_a_drag() {
    let shows = Shows::default();
    shows.start(1, On::Browser);
    let down = json!({"type": "down", "x": 5, "y": 5});
    shows.write(1, |e| note(e, &down, Before::Pressed(spot("card"))));
    assert!(!shows.dragged(1, Some((8.0, 9.0))));
    assert!(shows.dragged(1, Some((90.0, 5.0))));
    shows.write(1, |e| {
        note(e, &json!({"type": "up"}), Before::CameUp(spot("done")));
    });
    assert!(!shows.dragged(1, Some((90.0, 5.0))), "that press is over");
    let all = shows.all();
    let step = &all[&1].show.steps()[0];
    assert_eq!((step.act.as_str(), step.to.as_str()), ("drag", "done"));
}

#[test]
fn a_step_loses_card_numbers_and_all_its_text_when_the_secrets_cannot_be_read() {
    let mut s = Step {
        name: "4111 1111 1111 1111".into(),
        text: Some("tea".into()),
        ..Step::default()
    };
    clean(&mut s, None);
    assert!(!s.name.contains("1111"));
    assert_eq!((s.text, s.hidden), (None, true));
}

fn field(name: &str, field: Field) -> Spot {
    Spot {
        role: "entry".into(),
        field,
        ..spot(name)
    }
}

proptest::proptest! {
    // INV-show-1: text is written down only when the field had the keyboard before and after it
    #[test]
    fn text_whose_field_changed_meanwhile_is_not_written_down(
        parts in proptest::collection::vec(("[0-9]{1,4}", proptest::bool::ANY), 1..6),
    ) {
        let (user, code) = (field("User", Field::Open), field("Code", Field::Secret));
        let mut e = entry();
        e.show.typed(&user, "a");
        let mut kept = String::from("a");
        for (typed, moved) in parts {
            e.typing = Some(user.clone());
            e.sure(&user, if moved { &code } else { &user }, &typed);
            if moved {
                break;
            }
            kept.push_str(&typed);
        }
        let first = &e.show.steps()[0];
        let moved = e.typing.is_none();
        proptest::prop_assert_eq!(&first.text, &(!moved).then(|| kept.clone()));
        proptest::prop_assert_eq!(first.hidden, moved);
        for s in &e.show.steps()[1..] {
            proptest::prop_assert_eq!(&s.text, &None);
        }
    }
}

#[test]
fn only_plain_text_goes_on_without_a_look() {
    let text = |t: &str| adds(&json!({"type": "text", "text": t}));
    assert_eq!(text("a b").as_deref(), Some("a b"));
    assert_eq!((text(""), text("a\tb"), text("a\n")), (None, None, None));
    let key = |k: &str, mods: Value| adds(&json!({"type": "key", "key": k, "mods": mods}));
    assert_eq!(key("Backspace", json!([])), Some(BACK.to_string()));
    assert_eq!(key("Backspace", json!(["ctrl"])), None);
    assert_eq!(key("Tab", json!([])), None);
}

#[test]
fn a_backspace_among_the_text_takes_the_last_letter() {
    let user = field("User", Field::Open);
    let mut e = entry();
    e.show.typed(&user, "te");
    // the title of the window now says that something is not saved
    let titled = Spot {
        place: "editor *a.txt".into(),
        ..user.clone()
    };
    e.sure(&user, &titled, "ex\u{8}\u{8}a");
    assert_eq!(e.show.steps()[0].text.as_deref(), Some("tea"));
}

// INV-show-1
#[test]
fn keys_for_the_desktops_own_input_method_are_told_as_typing_and_not_as_letters() {
    let to = field("To", Field::Open);
    let mut e = entry();
    for key in ["j", "i", "3", "Shift"] {
        let v = json!({"type": "key", "key": key, "mods": [], "there": true});
        note(&mut e, &v, Before::Keyboard(to.clone()));
    }
    let [step] = e.show.steps() else {
        unreachable!("one step: {:?}", e.show.steps());
    };
    assert_eq!((step.act.as_str(), step.name.as_str()), ("type", "To"));
    assert_eq!((&step.text, step.hidden), (&None, true));
}
