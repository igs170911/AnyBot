use std::cell::RefCell;

use super::*;

type Calls = std::rc::Rc<RefCell<Vec<String>>>;

/// A desktop whose `ibus engine` and `fcitx5-remote` print these (`None`: not installed); it writes down each call.
fn desk(
    ibus: Option<&'static str>,
    fcitx: Option<&'static str>,
) -> (impl Fn(&str, &[&str]) -> Option<String>, Calls) {
    let calls = Calls::default();
    let seen = calls.clone();
    let run = move |program: &str, args: &[&str]| {
        seen.borrow_mut()
            .push(format!("{program} {}", args.join(" ")).trim().to_owned());
        match program {
            "ibus" => ibus.map(str::to_owned),
            "fcitx5-remote" => fcitx.map(str::to_owned),
            _ => None,
        }
    };
    (run, calls)
}

#[test]
fn chewing_is_put_aside_for_the_typing_and_comes_back() {
    let (run, calls) = desk(Some("chewing\n"), None);
    let restore = off(&run).unwrap();
    assert_eq!(restore, Restore::Ibus("chewing".into()));
    back(&run, restore);
    assert_eq!(
        *calls.borrow(),
        [
            "ibus engine",
            "ibus engine xkb:us::eng",
            "ibus engine chewing"
        ]
    );
}

#[test]
fn a_keyboard_layout_or_no_input_method_is_left_as_it_is() {
    for ibus in [Some("xkb:us::eng\n"), Some(""), None] {
        let (run, calls) = desk(ibus, Some("1\n"));
        assert_eq!(off(&run), None, "{ibus:?}");
        assert!(
            calls
                .borrow()
                .iter()
                .all(|c| c == "ibus engine" || c == "fcitx5-remote"),
            "{:?}",
            calls.borrow()
        );
    }
}

#[test]
fn fcitx_taking_keys_is_closed_and_opened_again() {
    let (run, calls) = desk(None, Some("2\n"));
    let restore = off(&run).unwrap();
    assert_eq!(restore, Restore::Fcitx);
    back(&run, restore);
    assert_eq!(
        *calls.borrow(),
        [
            "ibus engine",
            "fcitx5-remote",
            "fcitx5-remote -c",
            "fcitx5-remote -o"
        ]
    );
}

#[test]
fn the_desktop_runner_gives_what_a_program_printed_and_none_when_there_is_none() {
    assert_eq!(desktop("echo", &["hi"]).as_deref(), Some("hi\n"));
    assert_eq!(desktop("no-such-program-anybot", &[]), None);
}

#[test]
fn the_next_input_method_is_asked_of_fcitx_and_pressed_for_ibus() {
    fn fcitx(program: &str, args: &[&str]) -> Option<String> {
        match (program, args) {
            ("fcitx5-remote", []) => Some("2\n".to_owned()),
            ("fcitx5-remote", ["-t"]) => Some(String::new()),
            _ => None,
        }
    }
    fn ibus(program: &str, _: &[&str]) -> Option<String> {
        // fcitx5-remote with no fcitx running prints nothing it could mean
        Some(if program == "ibus" { "chewing\n" } else { "" }.to_owned())
    }
    assert_eq!(next(Some(fcitx)), Next::Done);
    assert_eq!(next(Some(ibus)), Next::Press("super+space"));
    assert_eq!(next(Some(|_, _| None)), Next::None);
}
