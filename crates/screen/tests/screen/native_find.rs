//! The computer over the fake driver: a name looked for through the whole window in front, and typing past the
//! person's input method (12-12 Ubuntu: Gmail's 「Send」 past the walk, 新酷音 turning typed letters into 注音).

use std::sync::{Arc, Mutex, PoisonError};

use anybot_screen::{Act, Backend};

use crate::native::{FakeInput, dir, log, native, writer};

#[tokio::test]
async fn a_name_is_looked_for_through_the_whole_window_in_front_and_only_what_holds_it_comes_back()
{
    let d = dir("find-named");
    let input = Arc::new(FakeInput {
        front: Some(writer()),
        ..FakeInput::default()
    });
    let n = native(&d, Some(input));
    let found = n.find("close document").await;
    assert_eq!(
        found.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
        ["Close Document"]
    );
    // keyed as a look keys it, so the number it gets is the one a later look gives it
    assert!(found[0].key.contains('#'), "{}", found[0].key);
    let asked = log(&d);
    assert!(asked.contains(r#""query":"close document""#), "{asked}");
    assert!(n.find("no such words anywhere").await.is_empty());
}

static DESKTOP: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// A desktop with 新酷音 on.
fn chewing_on(program: &str, args: &[&str]) -> Option<String> {
    DESKTOP
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(format!("{program} {}", args.join(" ")));
    (program == "ibus").then(|| "chewing\n".to_owned())
}

#[tokio::test]
async fn letters_typed_key_by_key_go_past_the_persons_input_method_which_comes_back_after() {
    let d = dir("type-past-ime");
    let input = Arc::new(FakeInput {
        front: Some(writer()),
        ..FakeInput::default()
    });
    let n = native(&d, Some(input.clone())).input_method_by(chewing_on);
    let typed = n
        .act(Act::Type {
            text: "hi a".into(),
            into: None,
            replace: false,
        })
        .await;
    assert!(typed.is_ok(), "{typed:?}");
    assert_eq!(input.calls(), ["type hi a"]);
    if !cfg!(target_os = "linux") {
        assert!(
            DESKTOP
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .is_empty()
        );
        return;
    }
    assert_eq!(
        *DESKTOP.lock().unwrap_or_else(PoisonError::into_inner),
        [
            "ibus engine",
            "ibus engine xkb:us::eng",
            "ibus engine chewing"
        ]
    );
}

// INV-live-10
#[tokio::test]
async fn a_key_for_the_input_method_of_the_desktop_leaves_it_on() {
    fn never(program: &str, _: &[&str]) -> Option<String> {
        unreachable!("{program} was run for one key")
    }
    let d = dir("key-to-ime");
    let input = Arc::new(FakeInput {
        front: Some(writer()),
        ..FakeInput::default()
    });
    let n: Arc<dyn Backend> = Arc::new(native(&d, Some(input.clone())).input_method_by(never));
    let j =
        serde_json::json!({"type": "key", "key": "j", "code": "KeyJ", "mods": [], "there": true});
    let done = anybot_screen::Person::default().input(&n, &j).await;
    assert!(done.is_ok(), "{done:?}");
    let calls = input.calls();
    assert_eq!(calls.last().map(String::as_str), Some("key 0 0x6a"));
    assert!(!calls.iter().any(|c| c.starts_with("type")), "{calls:?}");
}
