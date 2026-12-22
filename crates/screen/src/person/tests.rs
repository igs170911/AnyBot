use proptest::prelude::*;
use serde_json::json;

use super::*;
use crate::test_support::FakeScreen;

fn desk() -> (FakeScreen, Arc<dyn Backend>) {
    let fake = FakeScreen::demo();
    (fake.clone(), Arc::new(fake))
}

fn spot(kind: &str, more: &Value) -> Value {
    let mut v = json!({"type": kind, "x": 1, "y": 1, "w": 10, "h": 10});
    for (k, m) in more.as_object().unwrap() {
        v[k] = m.clone();
    }
    v
}

fn held(codes: &[&str], mods: &[&str], buttons: u64) -> Value {
    json!({"type": "held", "codes": codes, "mods": mods, "buttons": buttons})
}

/// What was done, short: `+ctrl`, `-Left`, `*c` (a tap), `[` and `]` (a button), `~` (the wheel).
fn told(fake: &FakeScreen) -> Vec<String> {
    let say = |a: &Act| match a {
        Act::Hold { key, down } => format!("{}{key}", if *down { "+" } else { "-" }),
        Act::Press {
            button, down, mods, ..
        } => {
            format!(
                "{}{button:?}{}",
                if *down { "[" } else { "]" },
                mods.join(",")
            )
        }
        Act::Key { combo } => format!("*{combo}"),
        Act::Type { text, .. } => format!("'{text}"),
        Act::Wheel { mods, .. } => format!("~{}", mods.join(",")),
        other => format!("{other:?}"),
    };
    fake.acts().iter().map(say).collect()
}

// FR-scr-15
#[tokio::test(start_paused = true)]
async fn alt_stays_down_from_one_tab_to_the_next_and_comes_up_when_the_page_says_so() {
    let (fake, screen) = desk();
    let person = Person::default();
    let tab = json!({"type": "key", "key": "Tab", "code": "Tab", "mods": ["alt"], "down": true});
    for v in [
        &tab,
        &held(&[], &["alt"], 0),
        &tab,
        &tab,
        &held(&[], &[], 0),
    ] {
        person.input(&screen, v).await.unwrap();
    }
    assert_eq!(
        told(&fake),
        ["+alt", "+Tab", "-Tab", "+Tab", "-Tab", "-alt"]
    );
}

// FR-scr-15
#[tokio::test(start_paused = true)]
async fn what_makes_a_character_is_typed_with_nothing_held_and_the_wheel_and_a_drag_hold_their_modifiers()
 {
    let (fake, screen) = desk();
    let person = Person::default();
    let all = [
        spot("wheel", &json!({"dy": 100, "mods": ["ctrl"]})),
        spot("wheel", &json!({"dy": 100, "mods": ["ctrl"]})),
        spot("down", &json!({"button": "middle", "mods": ["ctrl"]})),
        spot("up", &json!({"button": "middle", "mods": ["ctrl"]})),
        json!({"type": "key", "key": "c", "code": "KeyC", "mods": ["ctrl"], "down": true}),
        json!({"type": "text", "text": "a"}),
    ];
    for v in &all {
        person.input(&screen, v).await.unwrap();
    }
    let want = [
        "+ctrl", "~", "~", "[Middle", "]Middle", "-ctrl", "*ctrl+c", "'a",
    ];
    assert_eq!(told(&fake), want);
}

/// A desktop that can hold nothing (a Mac).
struct Bare(FakeScreen);

impl Backend for Bare {
    fn status(&self) -> anybot_tools::BoxFuture<'_, crate::Status> {
        self.0.status()
    }
    fn shot(&self) -> anybot_tools::BoxFuture<'_, Result<crate::Shot>> {
        self.0.shot()
    }
    fn front(&self) -> anybot_tools::BoxFuture<'_, Result<crate::App>> {
        self.0.front()
    }
    fn act(&self, act: Act) -> anybot_tools::BoxFuture<'_, Result<()>> {
        self.0.act(act)
    }
}

// FR-scr-15
#[tokio::test(start_paused = true)]
async fn a_desktop_that_holds_no_key_gets_each_press_whole_with_its_modifiers() {
    let fake = FakeScreen::demo();
    let screen: Arc<dyn Backend> = Arc::new(Bare(fake.clone()));
    let person = Person::default();
    let left = json!({"type": "key", "key": "ArrowLeft", "code": "ArrowLeft", "mods": ["shift"], "down": true});
    for v in [
        &left,
        &left,
        &spot("down", &json!({"button": "left", "mods": ["meta"]})),
    ] {
        person.input(&screen, v).await.unwrap();
    }
    assert_eq!(
        told(&fake),
        ["*shift+ArrowLeft", "*shift+ArrowLeft", "[Leftmeta"]
    );
    assert!(
        person
            .input(&screen, &json!({"type": "dance"}))
            .await
            .is_err()
    );
}

// INV-live-9
#[tokio::test(start_paused = true)]
async fn a_page_that_goes_quiet_lets_go_of_the_key_before_it_repeats_and_of_the_button_later() {
    let (fake, screen) = desk();
    let person = Person::default();
    let down =
        json!({"type": "key", "key": "Backspace", "code": "Backspace", "mods": [], "down": true});
    person
        .input(&screen, &spot("down", &json!({"button": "left"})))
        .await
        .unwrap();
    person.input(&screen, &down).await.unwrap();
    for _ in 0..10 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        person
            .input(&screen, &held(&["Backspace"], &[], 1))
            .await
            .unwrap();
    }
    assert_eq!(
        told(&fake),
        ["[Left", "+Backspace"],
        "told it is held: held"
    );
    // a desktop repeats a key after half a second
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(told(&fake)[2..], ["-Backspace"]);
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(told(&fake)[3..], ["]Left"]);
    // and what was let go is not pressed again by a page that only says it is still held
    person
        .input(&screen, &held(&["Backspace"], &[], 1))
        .await
        .unwrap();
    assert_eq!(told(&fake).len(), 4);
}

fn anything() -> impl Strategy<Value = (Value, u64)> {
    let mods = proptest::sample::subsequence(vec!["ctrl", "shift", "alt", "meta"], 0..=4);
    let key = proptest::sample::select(vec![
        ("ArrowLeft", "A"),
        ("Tab", "B"),
        ("c", "C"),
        ("F5", "D"),
    ]);
    let button = proptest::sample::select(vec!["left", "middle", "right"]);
    (0..7, mods, key, button, 0u64..8, 0u64..2000).prop_map(
        |(n, mods, (key, code), button, bits, rest)| {
            let v = match n {
                0 => spot("down", &json!({"button": button, "mods": mods})),
                1 => spot("up", &json!({"button": button, "mods": mods})),
                2 => spot("wheel", &json!({"dy": 5, "mods": mods})),
                3 => json!({"type": "text", "text": "x"}),
                4 => held(&[code], &mods, bits),
                5 => spot("move", &json!({"buttons": bits})),
                _ => json!({"type": "key", "key": key, "code": code, "mods": mods, "down": true}),
            };
            (v, rest)
        },
    )
}

proptest! {
    // INV-live-9: whatever the page tells and wherever it stops, all that went down is up in the end, each once
    #[test]
    fn nothing_stays_down_after_the_page_has_gone(all in proptest::collection::vec(anything(), 0..40)) {
        let rt = tokio::runtime::Builder::new_current_thread().enable_time().start_paused(true).build().unwrap();
        let down = rt.block_on(async {
            let (fake, screen) = desk();
            let person = Person::default();
            for (v, rest) in &all {
                person.input(&screen, v).await.unwrap();
                tokio::time::sleep(Duration::from_millis(*rest)).await;
            }
            drop(person);
            tokio::time::sleep(Duration::from_secs(3)).await;
            let mut down: Vec<String> = Vec::new();
            for a in fake.acts() {
                match a {
                    Act::Hold { key, down: true } => {
                        assert!(!down.contains(&key), "{key} pressed twice");
                        down.push(key);
                    }
                    Act::Hold { key, .. } => {
                        assert!(down.contains(&key), "{key} let go but not held");
                        down.retain(|d| *d != key);
                    }
                    Act::Press { button, down: true, .. } => down.push(format!("{button:?}")),
                    Act::Press { button, .. } => down.retain(|d| *d != format!("{button:?}")),
                    _ => {}
                }
            }
            down
        });
        prop_assert!(down.is_empty(), "still down: {down:?}");
    }
}
