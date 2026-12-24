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
    Entry {
        on: On::Browser,
        show: Show::default(),
        down: None,
        since: Instant::now(),
    }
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
