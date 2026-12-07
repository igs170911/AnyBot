//! The person's input to the live view of a screen (FR-scr-15): a click, wheel turn or key from the page
//! turned into an action on the screen. (The picture is video: `anybot-stream`.)

use serde_json::Value;

use crate::backend::{Act, Backend, Error, Result};

fn number(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::as_f64)
}

/// A point of the picture the page showed (`x`, `y` in a picture of `w`×`h`) as a point of the screen.
fn point(input: &Value, native: (u32, u32)) -> Option<(i32, i32)> {
    let (x, y) = (number(input, "x")?, number(input, "y")?);
    let w = number(input, "w").filter(|w| *w > 0.0)?;
    let h = number(input, "h").filter(|h| *h > 0.0)?;
    let at = |v: f64, shown: f64, screen: u32| {
        ((v / shown).clamp(0.0, 1.0) * f64::from(screen)).round() as i32
    };
    let (sw, sh) = (native.0.max(1), native.1.max(1));
    Some((
        at(x, w, sw).min(i32::try_from(sw).unwrap_or(i32::MAX) - 1),
        at(y, h, sh).min(i32::try_from(sh).unwrap_or(i32::MAX) - 1),
    ))
}

fn names(input: &Value, key: &str) -> Vec<String> {
    input
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect()
}

/// A key the person pressed (`key` is a DOM key name, `mods` the modifier keys held) as an action: a character
/// with no modifier but shift is typed, anything else is a combo (`ctrl+a`, `Left`, `shift+Tab`).
fn key_act(input: &Value) -> Option<Act> {
    let key = input.get("key")?.as_str()?;
    let mods = names(input, "mods");
    let typed = key.chars().count() == 1 && mods.iter().all(|m| m == "shift");
    if typed {
        return Some(Act::Type {
            text: key.to_owned(),
            into: None,
            replace: false,
        });
    }
    let key = if key == " " { "space" } else { key };
    let mut combo = mods;
    combo.push(key.to_owned());
    Some(Act::Key {
        combo: combo.join("+"),
    })
}

/// What the person did in the live view, as an action on a screen of `native` pixels: `move`, `down` and `up`
/// (a button; with `button` `right` or `left`, and `mods`), `wheel` (with `dy`), `key` (with `mods`) and `text`.
/// A point is in the picture the page showed (`w`, `h` are its size). `None` for what is not an input.
pub fn input_act(input: &Value, native: (u32, u32)) -> Option<Act> {
    match input.get("type")?.as_str()? {
        "move" => Some(Act::Move {
            at: point(input, native)?,
        }),
        kind @ ("down" | "up") => Some(Act::Press {
            at: point(input, native)?,
            right: input.get("button").and_then(Value::as_str) == Some("right"),
            down: kind == "down",
            mods: names(input, "mods"),
        }),
        "wheel" => {
            let dy = number(input, "dy")?;
            // a notch of a wheel is about a hundred pixels
            let lines = (dy / 100.0).round() as i32;
            let lines = if lines == 0 {
                dy.signum() as i32
            } else {
                lines
            };
            Some(Act::Scroll {
                at: point(input, native)?,
                lines: lines.clamp(-20, 20),
            })
        }
        "key" => key_act(input),
        "text" => Some(Act::Type {
            text: input.get("text")?.as_str()?.to_owned(),
            into: None,
            replace: false,
        }),
        _ => None,
    }
}

/// What the person did in the live view, done on `screen`: placed by the size of the picture the view shows (known
/// without taking a picture where the backend can tell, so the click lands at once).
pub async fn person_input(screen: &dyn Backend, input: &Value) -> Result<()> {
    let size = match screen.live_size().await {
        Some(size) => size,
        None => {
            let f = screen.live().await?;
            (f.w, f.h)
        }
    };
    let act = input_act(input, size).ok_or_else(|| Error::Failed("not an input".to_owned()))?;
    screen.act_by_person(act).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // FR-scr-15
    #[test]
    fn a_press_on_the_picture_lands_on_the_screen_pixel_it_shows() {
        let down = json!({"type": "down", "x": 640, "y": 360, "w": 1280, "h": 720, "button": "right", "mods": ["ctrl"]});
        assert_eq!(
            input_act(&down, (2560, 1440)),
            Some(Act::Press {
                at: (1280, 720),
                right: true,
                down: true,
                mods: vec!["ctrl".to_owned()],
            })
        );
        let up = json!({"type": "up", "x": 640, "y": 360, "w": 1280, "h": 720});
        assert!(matches!(
            input_act(&up, (2560, 1440)),
            Some(Act::Press {
                right: false,
                down: false,
                ..
            })
        ));
        // the edge is a pixel of the screen, not one past it
        let edge = json!({"type": "down", "x": 1280, "y": 720, "w": 1280, "h": 720});
        let Some(Act::Press { at, .. }) = input_act(&edge, (1280, 720)) else {
            unreachable!("a press");
        };
        assert_eq!(at, (1279, 719));
        assert_eq!(input_act(&json!({"type": "down", "x": 1}), (10, 10)), None);
    }

    // FR-scr-15
    #[tokio::test]
    async fn the_persons_press_reaches_the_screen_and_a_non_input_does_not() {
        let screen = crate::test_support::FakeScreen::demo();
        let down = json!({"type": "down", "x": 1, "y": 1, "w": 2, "h": 2});
        assert!(person_input(&screen, &down).await.is_ok());
        assert!(matches!(
            screen.acts().as_slice(),
            [Act::Press { down: true, .. }]
        ));
        assert!(
            person_input(&screen, &json!({"type": "dance"}))
                .await
                .is_err()
        );
        assert_eq!(screen.acts().len(), 1);
    }

    // FR-scr-15
    #[test]
    fn the_pointer_moves_where_the_picture_shows_it() {
        let m = json!({"type": "move", "x": 50, "y": 25, "w": 100, "h": 50});
        assert_eq!(input_act(&m, (200, 100)), Some(Act::Move { at: (100, 50) }));
    }

    #[test]
    fn the_wheel_turns_the_screen_by_lines() {
        let wheel =
            json!({"type": "wheel", "x": 10, "y": 10, "w": 100, "h": 100, "dx": 0, "dy": 250});
        assert_eq!(
            input_act(&wheel, (100, 100)),
            Some(Act::Scroll {
                at: (10, 10),
                lines: 3
            })
        );
        let small = json!({"type": "wheel", "x": 10, "y": 10, "w": 100, "h": 100, "dy": -4});
        assert!(matches!(
            input_act(&small, (100, 100)),
            Some(Act::Scroll { lines: -1, .. })
        ));
        assert_eq!(input_act(&json!({"type": "dance"}), (1, 1)), None);
    }

    // FR-scr-15
    #[test]
    fn keys_are_typed_or_are_combos_with_the_modifiers_held() {
        let typed = |v: Value| input_act(&v, (1, 1));
        let ty = |s: &str| {
            Some(Act::Type {
                text: s.to_owned(),
                into: None,
                replace: false,
            })
        };
        let combo = |s: &str| {
            Some(Act::Key {
                combo: s.to_owned(),
            })
        };
        assert_eq!(
            typed(json!({"type": "key", "key": "a", "mods": []})),
            ty("a")
        );
        assert_eq!(
            typed(json!({"type": "key", "key": "A", "mods": ["shift"]})),
            ty("A")
        );
        assert_eq!(typed(json!({"type": "key", "key": "a"})), ty("a"));
        assert_eq!(
            typed(json!({"type": "key", "key": "Enter", "mods": []})),
            combo("Enter")
        );
        assert_eq!(
            typed(json!({"type": "key", "key": "c", "mods": ["ctrl"]})),
            combo("ctrl+c")
        );
        assert_eq!(
            typed(json!({"type": "key", "key": "Tab", "mods": ["ctrl", "shift"]})),
            combo("ctrl+shift+Tab")
        );
        assert_eq!(
            typed(json!({"type": "key", "key": " ", "mods": ["alt"]})),
            combo("alt+space")
        );
        assert_eq!(typed(json!({"type": "text", "text": "你好"})), ty("你好"));
        // a combo the keyboard knows how to press
        for k in [
            "ctrl+c",
            "alt+space",
            "ctrl+shift+Tab",
            "ArrowLeft",
            "meta+PageDown",
        ] {
            assert!(crate::keys::parse_combo(k).is_some(), "{k}");
        }
    }
}
