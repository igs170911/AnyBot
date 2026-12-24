//! The screen of the program is a `Prepared` around the real one: whatever the real one can say must come through it.
//! The evaluations use the real one directly, so a method left out here is missed by all of them (the person at the
//! desk was not given way to, and the open windows were never listed, in the running program).

use std::sync::Arc;
use std::time::Duration;

use anybot_screen::test_support::FakeScreen;
use anybot_screen::{Activity, App, Backend, Opener, Prepared, Rect, WindowInfo};

use crate::provision::ready_provision;

/// The names of the functions in `source` from the line `from` to the end of that block.
fn methods(source: &str, from: &str) -> Vec<String> {
    source
        .lines()
        .skip_while(|l| !l.starts_with(from))
        .take_while(|l| *l != "}")
        .filter_map(|l| l.strip_prefix("    fn "))
        .filter_map(|l| l.split(['(', '<']).next())
        .map(str::to_owned)
        .collect()
}

// INV-screen-9
#[test]
fn everything_a_backend_can_say_is_passed_on_by_the_one_the_program_uses() {
    let all = methods(include_str!("../../src/backend.rs"), "pub trait Backend");
    let passed = methods(
        include_str!("../../src/prepared.rs"),
        "impl Backend for Prepared",
    );
    assert!(all.len() > 15, "{all:?}");
    let missing: Vec<&String> = all.iter().filter(|m| !passed.contains(m)).collect();
    assert!(missing.is_empty(), "Prepared does not pass on {missing:?}");
}

// INV-screen-9
#[tokio::test]
async fn the_person_the_windows_and_the_front_window_come_through_the_prepared_screen() {
    let person = Arc::new(Activity::with(
        Duration::from_millis(20),
        Duration::from_secs(1),
    ));
    let fake = FakeScreen::demo().watching(person.clone());
    let calc = WindowInfo {
        app: "calc".into(),
        title: "Calculator".into(),
        active: true,
        ..WindowInfo::default()
    };
    fake.set_windows(vec![calc.clone()]);
    let opener: Opener = Arc::new(move |_| Ok(Arc::new(fake.clone()) as Arc<dyn Backend>));
    let screen = Prepared::new(ready_provision("wired"), Some(opener), || true);
    let front = App {
        program: "calc".into(),
        title: "Calculator".into(),
    };
    assert_eq!(screen.front().await, Ok(front.clone()));
    let activity = screen.user_activity().map(|a| Arc::ptr_eq(&a, &person));
    assert_eq!(activity, Some(true));
    assert_eq!(screen.windows().await, [calc]);
    let whole = Rect {
        x: 0,
        y: 0,
        w: 1280,
        h: 720,
    };
    assert_eq!(screen.front_rect(&front).await, Some(whole));
}
