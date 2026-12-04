//! The live picture of a screen and the person's input to it (FR-scr-14, FR-scr-15): a frame
//! made small enough to send about three times a second, and a click, wheel turn or key from
//! the page turned into an action on the screen.

use serde_json::Value;

use crate::backend::Act;
use crate::frame::Frame;

/// The longest side of the live picture; the screen's own size is sent next to it.
pub const LIVE_EDGE: u32 = 1280;
/// JPEG quality of the live picture: a desktop stays readable at a fraction of a PNG's size.
const JPEG_QUALITY: u8 = 70;

/// One live frame, ready to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// The JPEG.
    pub image: Vec<u8>,
    /// Its media type.
    pub mime: &'static str,
    /// Size of the picture.
    pub w: u32,
    pub h: u32,
    /// Size of the screen it shows.
    pub screen_w: u32,
    pub screen_h: u32,
    /// The same for the same pixels: a still screen is not sent again.
    pub fingerprint: u64,
}

/// `frame` shrunk to [`LIVE_EDGE`] on its long side.
fn shrunk(frame: &Frame) -> Frame {
    let long = frame.w.max(frame.h).max(1);
    if long <= LIVE_EDGE {
        return frame.clone();
    }
    let scale = f64::from(LIVE_EDGE) / f64::from(long);
    let shrink = |n: u32| ((f64::from(n) * scale).round() as u32).max(1);
    frame.resized(shrink(frame.w), shrink(frame.h))
}

fn encode(frame: &Frame, shown: &Frame, fingerprint: u64) -> Picture {
    let mut image = Vec::new();
    let sides = (u16::try_from(shown.w), u16::try_from(shown.h));
    if let (Ok(w), Ok(h)) = sides {
        // writing into memory cannot fail
        let _ = jpeg_encoder::Encoder::new(&mut image, JPEG_QUALITY).encode(
            &shown.rgba,
            w,
            h,
            jpeg_encoder::ColorType::Rgba,
        );
    }
    Picture {
        image,
        mime: "image/jpeg",
        w: shown.w,
        h: shown.h,
        screen_w: frame.w,
        screen_h: frame.h,
        fingerprint,
    }
}

/// The live picture of `frame`.
pub fn picture(frame: &Frame) -> Picture {
    let shown = shrunk(frame);
    let fingerprint = shown.fingerprint();
    encode(frame, &shown, fingerprint)
}

/// The live picture of `frame`, or `None` when it looks the same as the one with fingerprint `last`
/// (the small picture is compared, and a still screen is not encoded at all).
pub fn picture_unless(frame: &Frame, last: Option<u64>) -> Option<Picture> {
    let shown = shrunk(frame);
    let fingerprint = shown.fingerprint();
    (last != Some(fingerprint)).then(|| encode(frame, &shown, fingerprint))
}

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

/// What the person did in the live view, as an action on a screen of `native` pixels.
/// `click`, `wheel` (with `dy`) and `key` carry what the browser's live view sends; a point is in the
/// picture the page showed (`w`, `h` are its size). `None` for what is not an input.
pub fn input_act(input: &Value, native: (u32, u32)) -> Option<Act> {
    match input.get("type")?.as_str()? {
        "click" => Some(Act::Click {
            at: point(input, native)?,
            element: None,
            right: false,
            double: false,
            mods: Vec::new(),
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
        "key" => {
            let key = input.get("key")?.as_str()?;
            if key.chars().count() == 1 {
                Some(Act::Type {
                    text: key.to_owned(),
                    into: None,
                })
            } else {
                Some(Act::Key {
                    combo: key.to_owned(),
                })
            }
        }
        "text" => Some(Act::Type {
            text: input.get("text")?.as_str()?.to_owned(),
            into: None,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // FR-scr-14
    #[test]
    fn a_big_screen_is_sent_smaller_and_the_same_pixels_have_the_same_fingerprint() {
        let big = Frame::new(2560, 1440, [10, 20, 30, 255]);
        let p = picture(&big);
        assert_eq!((p.w, p.h), (1280, 720));
        assert_eq!((p.screen_w, p.screen_h), (2560, 1440));
        assert!(p.image.starts_with(&[0xff, 0xd8]));
        assert_eq!(p.mime, "image/jpeg");
        assert!(picture_unless(&big, Some(p.fingerprint)).is_none());
        assert!(picture_unless(&big, None).is_some());
        assert_eq!(p.fingerprint, picture(&big).fingerprint);
        let small = picture(&Frame::new(800, 600, [0; 4]));
        assert_eq!((small.w, small.h), (800, 600));
        assert_ne!(small.fingerprint, p.fingerprint);
    }

    // FR-scr-15
    #[test]
    fn a_click_on_the_picture_lands_on_the_screen_pixel_it_shows() {
        let click = json!({"type": "click", "x": 640, "y": 360, "w": 1280, "h": 720});
        assert_eq!(
            input_act(&click, (2560, 1440)),
            Some(Act::Click {
                at: (1280, 720),
                element: None,
                right: false,
                double: false,
                mods: vec![],
            })
        );
        // the edge is a pixel of the screen, not one past it
        let edge = json!({"type": "click", "x": 1280, "y": 720, "w": 1280, "h": 720});
        let Some(Act::Click { at, .. }) = input_act(&edge, (1280, 720)) else {
            unreachable!("a click");
        };
        assert_eq!(at, (1279, 719));
        assert_eq!(input_act(&json!({"type": "click", "x": 1}), (10, 10)), None);
    }

    #[test]
    fn the_wheel_and_the_keys_become_scrolling_and_typing() {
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
        assert_eq!(
            input_act(&json!({"type": "key", "key": "a"}), (1, 1)),
            Some(Act::Type {
                text: "a".into(),
                into: None
            })
        );
        assert_eq!(
            input_act(&json!({"type": "key", "key": "Enter"}), (1, 1)),
            Some(Act::Key {
                combo: "Enter".into()
            })
        );
        assert_eq!(input_act(&json!({"type": "dance"}), (1, 1)), None);
    }
}
