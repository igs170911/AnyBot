//! Tests of what the person does on the screen of the host in the live view.

use anybot_screen::{Act, Button, Error, NotReady};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde_json::{Value, json};

use super::{Driver, not_done};
use crate::api::screen::tests::{login_with_screen, put};
use crate::state::AppState;

async fn send(state: &AppState, body: Value) -> Result<(), StatusCode> {
    driven(&Driver::new(state.db().clone(), 1, None), state, body).await
}

async fn driven(driver: &Driver, state: &AppState, body: Value) -> Result<(), StatusCode> {
    let done = driver.input(state, &body).await;
    done.map_err(|e| e.into_response().status())
}

// FR-scr-15
#[tokio::test]
async fn input_needs_taken_and_lands_in_screen_pixels() {
    let (mut c, state, fake) = login_with_screen("screen_input").await;
    // the picture the page shows is half the size of the screen: (40, 110) there is (80, 220) here
    let at = json!({"x": 40, "y": 110, "w": 640, "h": 360});
    let press = |kind: &str, extra: Value| {
        let mut v = at.clone();
        v["type"] = json!(kind);
        v["button"] = json!("right");
        v["mods"] = extra;
        v
    };
    assert_eq!(
        send(&state, press("down", json!([]))).await,
        Err(StatusCode::CONFLICT)
    );
    assert!(fake.acts().is_empty());
    // nothing to say about what is held when the screen is not in the person's hands
    assert_eq!(send(&state, json!({"type": "held"})).await, Ok(()));
    put(&mut c, 1, true).await;
    let driver = Driver::new(state.db().clone(), 1, None);
    for body in [
        press("down", json!(["ctrl"])),
        json!({"type": "move", "x": 41, "y": 111, "w": 640, "h": 360}),
        press("up", json!(["ctrl"])),
        json!({"type": "key", "key": "c", "mods": ["ctrl"]}),
        json!({"type": "key", "key": "Enter", "mods": []}),
        json!({"type": "text", "text": "你好"}),
    ] {
        assert_eq!(driven(&driver, &state, body).await, Ok(()));
    }
    let acts = fake.acts();
    let ctrl = |down| Act::Hold {
        key: "ctrl".to_owned(),
        down,
    };
    let press = |down| Act::Press {
        at: (80, 220),
        button: Button::Right,
        down,
        mods: Vec::new(),
    };
    assert_eq!(
        acts,
        vec![
            ctrl(true),
            press(true),
            Act::Move { at: (82, 222) },
            press(false),
            ctrl(false),
            Act::Key {
                combo: "ctrl+c".into()
            },
            Act::Key {
                combo: "Enter".into()
            },
            Act::Type {
                text: "你好".into(),
                into: None,
                replace: false,
            },
        ]
    );
    // what the page cannot say is refused
    assert_eq!(
        send(&state, json!({"type": "dance"})).await,
        Err(StatusCode::BAD_REQUEST)
    );
}

// FR-scr-15
#[tokio::test]
async fn the_input_is_written_as_a_record_without_the_text_typed() {
    let (mut c, state, _fake) = login_with_screen("screen_input_record").await;
    put(&mut c, 1, true).await;
    let driver = Driver::new(state.db().clone(), 1, None);
    let wheel = json!({"type": "wheel", "x": 1, "y": 1, "w": 10, "h": 10, "dy": 100});
    for body in [
        json!({"type": "text", "text": "hunter2"}),
        // a pointer that only moved and keys still held are not written down, a wheel that goes on turning once
        json!({"type": "move", "x": 1, "y": 1, "w": 10, "h": 10}),
        json!({"type": "held", "codes": [], "mods": [], "buttons": 0}),
        wheel.clone(),
        wheel,
        json!({"type": "key", "key": "Enter", "mods": []}),
    ] {
        assert_eq!(driven(&driver, &state, body).await, Ok(()));
    }
    let mut inputs: Vec<String> = Vec::new();
    for _ in 0..100 {
        let events = state.db().read_since(0, 1000).await.unwrap_or_default();
        inputs = events
            .iter()
            .filter(|e| e.data.kind == "screen.input")
            .map(|e| e.data.body.clone())
            .collect();
        if inputs.len() > 2 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(inputs.len(), 3, "{inputs:?}");
    for (note, kind) in inputs.iter().zip(["text", "wheel", "key"]) {
        assert!(note.contains(kind) && !note.contains("hunter2"), "{note}");
    }
}

// INV-live-13
#[test]
fn a_press_on_the_stop_sharing_button_is_told_apart_from_one_that_failed() {
    let told = |e: Error| not_done(&e).into_response().status();
    let stop = Error::NotReady(NotReady::new("stops_sharing"));
    assert_eq!(told(stop), StatusCode::CONFLICT);
    let failed = Error::Failed("portal: no".to_owned());
    assert_eq!(told(failed), StatusCode::BAD_REQUEST);
}
