//! Text that is added to a field goes after what the field holds, though the field is clicked first and a click puts the
//! caret where it lands: in the middle.

use std::sync::Arc;

use anybot_screen::{Act, Backend, Element};
use proptest::prelude::*;

use crate::native::{FakeInput, dir, field, log, native};

const MAC: bool = cfg!(target_os = "macos");

/// What a field that held `held` holds after the desktop did `calls`, as a person's field would.
fn after(held: &str, calls: &[String]) -> String {
    let mut text: Vec<char> = held.chars().collect();
    let (mut from, mut to) = (0, 0);
    let (all, end) = if MAC {
        ("key 64 0x61", "key 64 0xff54")
    } else {
        ("key 4 0x61", "key 4 0xff57")
    };
    for c in calls {
        if c.starts_with("click") {
            (from, to) = (text.len() / 2, text.len() / 2);
        } else if c == all {
            (from, to) = (0, text.len());
        } else if c == end {
            (from, to) = (text.len(), text.len());
        } else if let Some(typed) = c.strip_prefix("type ") {
            text.splice(from..to, typed.chars());
            from += typed.chars().count();
            to = from;
        }
    }
    text.into_iter().collect()
}

fn box_of(role: &str) -> Element {
    Element {
        role: role.to_owned(),
        ..field()
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: ProptestConfig::default().cases.min(16), ..ProptestConfig::default() })]
    // INV-screen-17: 12-31, the link of a comment went into the middle of its second line
    #[test]
    fn what_is_added_to_a_field_goes_after_what_it_holds(
        held in "[a-z ]{0,20}", text in "[a-z]{1,8}", replace in any::<bool>(),
        role in prop::sample::select(vec!["entry", "text", "text box", "text field", "text area", "edit"]),
    ) {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let input = Arc::new(FakeInput::default());
        let did = rt.block_on(async {
            let n = native(&dir("append"), Some(input.clone()));
            let into = Some(box_of(role));
            n.act(Act::Type { text: text.clone(), into, replace }).await
        });
        prop_assert_eq!(did, Ok(()));
        let want = if replace { text } else { format!("{held}{text}") };
        prop_assert_eq!(after(&held, &input.calls()), want);
    }
}

// INV-screen-17: in a terminal the key is a word for the program in it, in a document the end may be pages away
#[tokio::test]
async fn a_terminal_or_a_document_is_only_clicked() {
    for role in ["terminal", "document text", "paragraph"] {
        let input = Arc::new(FakeInput::default());
        let n = native(&dir("append-not"), Some(input.clone()));
        let typed = Act::Type {
            text: "x".into(),
            into: Some(box_of(role)),
            replace: false,
        };
        assert!(n.act(typed).await.is_ok());
        assert_eq!(
            input.calls(),
            ["click (120, 210) Left x1 mods=0", "type x"],
            "{role}"
        );
    }
}

// INV-screen-17
#[tokio::test]
async fn where_the_driver_types_the_caret_goes_to_the_end_and_is_not_moved_again() {
    let d = dir("append-driver");
    let typed = Act::Type {
        text: "more".into(),
        into: Some(box_of("entry")),
        replace: false,
    };
    assert!(native(&d, None).act(typed).await.is_ok());
    let l = log(&d);
    let lines: Vec<&str> = l.lines().filter(|l| !l.starts_with("telemetry")).collect();
    assert_eq!(lines.len(), 3, "{l}");
    assert!(lines[0].starts_with("click ") && lines[0].contains(r#""x":120"#));
    let key = if MAC { "Down" } else { "End" };
    assert!(lines[1].starts_with("press_key ") && lines[1].contains(&format!(r#""key":"{key}""#)));
    assert!(lines[2].starts_with("type_text ") && !lines[2].contains(r#""x""#));
}
