//! The screen of the program is a `Prepared` around the real one: whatever the real one can say must come through it.
//! The evaluations use the real one directly, so a method left out here is missed by all of them (the person at the
//! desk was not given way to, and the open windows were never listed, in the running program).

use std::sync::Arc;
use std::time::Duration;

use anybot_screen::test_support::FakeScreen;
use anybot_screen::{
    Act, Activity, App, Backend, Element, Error, NotReady, Opener, Prepared, Rect, WindowInfo,
};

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

/// An element of a long page at `y`.
fn far(name: &str, y: i32) -> Element {
    Element {
        key: name.into(),
        name: name.into(),
        rect: Rect {
            x: 100,
            y,
            w: 80,
            h: 20,
        },
        ..Element::default()
    }
}

// INV-screen-9
#[tokio::test]
async fn what_is_looked_for_and_done_on_the_prepared_screen_reaches_the_real_one() {
    let fake = FakeScreen::demo();
    let window = |id, title: &str| WindowInfo {
        app: "calc".into(),
        title: title.into(),
        id,
        ..WindowInfo::default()
    };
    fake.set_windows(vec![window(1, "One"), window(2, "Two")]);
    fake.set_far(vec![far("Footer", 3000)]);
    fake.set_deep(vec![far("Send", 40)]);
    fake.set_cursor(Some((7, 8)));
    let real = fake.clone();
    let opener: Opener = Arc::new(move |_| Ok(Arc::new(real.clone()) as Arc<dyn Backend>));
    let screen = Prepared::new(ready_provision("wired-all"), Some(opener), || true)
        .with_retry_cooldown(Duration::ZERO)
        .with_peek_age(Duration::ZERO);
    // nothing is opened by asking what is known without opening it
    assert_eq!(screen.cursor(), None);
    assert!(!screen.holds("shift"));
    screen.wake();

    assert_eq!(screen.raise(&window(2, "Two")).await, Ok(true));
    let active: Vec<bool> = screen.windows().await.iter().map(|w| w.active).collect();
    assert_eq!(active, [false, true]);
    assert_eq!(screen.raise(&window(9, "Gone")).await, Ok(false));
    // this one's desktop closes no windows
    assert_eq!(screen.close(&window(2, "Two")).await, Ok(false));

    let found = screen.find("send").await;
    assert_eq!(found.iter().map(|e| &e.name).collect::<Vec<_>>(), ["Send"]);
    let below = screen.beyond("footer").await;
    assert_eq!(below.len(), 1);
    assert_eq!((below[0].name.as_str(), below[0].rect.y), ("Footer", 3000));

    assert_eq!(screen.cursor(), Some((7, 8)));
    assert!(screen.holds("shift") && !screen.holds("a"));
    let act = Act::Move { at: (3, 4) };
    assert_eq!(screen.act_by_person(act.clone()).await, Ok(()));
    assert_eq!(fake.acts(), [act]);
    screen.wake();

    // the pictures: a look with one already taken, the live view and the live video, all of the same screen
    let live = screen.live().await.unwrap();
    let size = (live.w, live.h);
    let shot = screen.shot_of(live).await.unwrap();
    assert!(!shot.elements.is_empty());
    assert_eq!((shot.frame.w, shot.frame.h), size);
    let raw = screen.look(Duration::ZERO).await.unwrap().unwrap();
    assert_eq!((raw.w, raw.h), size);
    assert_eq!(screen.live_size().await, fake.live_size().await);
}

// INV-screen-9
#[tokio::test]
async fn a_screen_that_cannot_be_opened_says_why_and_has_nothing_to_show() {
    let opener: Opener = Arc::new(|_| Err(NotReady::new("driver_failed")));
    let screen = Prepared::new(ready_provision("wired-none"), Some(opener), || true);
    let window = WindowInfo::default();
    // what lists or measures is empty
    assert!(screen.windows().await.is_empty());
    assert!(screen.find("Send").await.is_empty());
    assert!(screen.beyond("Send").await.is_empty());
    assert_eq!(screen.live_size().await, None);
    assert_eq!(screen.front_rect(&App::default()).await, None);
    assert!(screen.user_activity().is_none());
    // what was to be done or seen fails with the reason
    let why = Error::NotReady(NotReady::new("driver_failed"));
    let act = Act::Move { at: (1, 1) };
    assert_eq!(screen.act(act.clone()).await, Err(why.clone()));
    assert_eq!(screen.act_by_person(act).await, Err(why.clone()));
    assert_eq!(screen.raise(&window).await, Err(why.clone()));
    assert_eq!(screen.close(&window).await, Err(why.clone()));
    assert_eq!(screen.live().await.err(), Some(why.clone()));
    assert_eq!(screen.look(Duration::ZERO).await.err(), Some(why));
}
