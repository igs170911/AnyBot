//! A code only a person may read (#585): a picture (a canvas or an image) next to a field or a heading that asks for a
//! verification code. The model never solves it: the picture is covered before it leaves the machine, every look says
//! to hand the step over, and typing into the code field is refused. The person reads it in the live view, which is
//! not covered.

use crate::backend::{Element, Rect, Shot};

/// Words that say a field or a heading asks for a code (traditional and simplified Chinese, English).
const WORDS: &[&str] = &[
    crate::words::OTP_ZH,
    crate::words::OTP_CN,
    crate::words::AUTH_CODE_ZH,
    crate::words::AUTH_CODE_CN,
    "captcha",
    "verification code",
    "security code",
    "enter the code",
    "enter the characters",
];

/// How far a picture may be from the words and still be their code, in screen pixels.
const NEAR: i32 = 400;

/// Whether `text` asks for a code.
pub(crate) fn asks_code(text: &str) -> bool {
    let low = text.to_lowercase();
    WORDS.iter().any(|w| low.contains(w))
}

fn picture(e: &Element) -> bool {
    let role = e.role.to_lowercase();
    ["canvas", "image", "img", "graphic", "picture"]
        .iter()
        .any(|r| role.contains(r))
}

fn near(a: Rect, b: Rect) -> bool {
    let dx = (a.x - (b.x + b.w)).max(b.x - (a.x + a.w)).max(0);
    let dy = (a.y - (b.y + b.h)).max(b.y - (a.y + a.h)).max(0);
    dx <= NEAR && dy <= NEAR
}

fn holds_text(e: &Element) -> bool {
    let role = e.role.to_lowercase();
    role.contains("entry") || role.contains("text") || role.contains("edit")
}

/// The code pictures of `shot` (their indexes) and the key of the field the code goes in, when there is a code.
fn find(shot: &Shot) -> Option<(Vec<usize>, Option<String>)> {
    let asking: Vec<&Element> = shot
        .elements
        .iter()
        .filter(|e| !picture(e) && (asks_code(&e.name) || asks_code(&e.value)))
        .collect();
    let pictures: Vec<usize> = shot
        .elements
        .iter()
        .enumerate()
        .filter(|(_, e)| picture(e) && asking.iter().any(|w| near(w.rect, e.rect)))
        .map(|(i, _)| i)
        .collect();
    if pictures.is_empty() {
        return None;
    }
    let field = asking.iter().find(|e| holds_text(e)).map(|e| e.key.clone());
    Some((pictures, field))
}

/// Whether `shot` shows a code only a person may read.
pub(crate) fn shown(shot: &Shot) -> bool {
    find(shot).is_some()
}

/// What a look found of a code: the key of its field, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    pub field: Option<String>,
}

/// Cover the code pictures of `shot` (black on the picture, named as covered); what was found.
pub(crate) fn cover(shot: &mut Shot) -> Option<Found> {
    let (pictures, field) = find(shot)?;
    for i in pictures {
        if let Some(e) = shot.elements.get_mut(i) {
            shot.frame.fill(e.rect, [0, 0, 0, 255]);
            crate::words::COVERED_CODE.clone_into(&mut e.name);
        }
    }
    Some(Found { field })
}

/// Whether `e` is the field a code goes in.
pub(crate) fn is_code_field(e: &Element) -> bool {
    !picture(e) && holds_text(e) && asks_code(&e.name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::App;
    use crate::frame::Frame;

    fn el(key: &str, role: &str, name: &str, x: i32, y: i32) -> Element {
        Element {
            key: key.into(),
            role: role.into(),
            name: name.into(),
            rect: Rect {
                x,
                y,
                w: 200,
                h: 60,
            },
            ..Element::default()
        }
    }

    fn shot(elements: Vec<Element>) -> Shot {
        Shot {
            frame: Frame::new(1600, 1000, [255; 4]),
            elements,
            front: App::default(),
        }
    }

    // FR-scr-4, FR-scr-16
    #[test]
    fn a_picture_next_to_a_code_field_is_covered_and_its_field_is_found() {
        let mut s = shot(vec![
            el("h", "heading", "請輸入驗證碼", 100, 100),
            el("c", "canvas", "", 100, 180),
            el("f", "entry", "驗證碼", 100, 260),
            el("logo", "image", "Logo", 1300, 900),
        ]);
        assert!(shown(&s));
        let found = cover(&mut s);
        assert_eq!(found.and_then(|f| f.field).as_deref(), Some("f"));
        assert_eq!(s.elements[1].name, crate::words::COVERED_CODE);
        let px = |x: usize, y: usize| s.frame.rgba[(y * 1600 + x) * 4];
        assert_eq!(px(150, 200), 0);
        // a picture far away is not the code's
        assert_eq!(s.elements[3].name, "Logo");
        assert_eq!(px(1350, 920), 255);
        assert!(is_code_field(&s.elements[2]) && !is_code_field(&s.elements[0]));
    }

    #[test]
    fn a_code_field_with_no_picture_or_a_picture_with_no_code_is_not_a_code_to_cover() {
        let mut sms = shot(vec![el("f", "entry", "Verification code", 100, 100)]);
        assert!(!shown(&sms) && cover(&mut sms).is_none());
        let mut photo = shot(vec![
            el("p", "image", "Cat", 100, 100),
            el("f", "entry", "Name", 100, 200),
        ]);
        assert!(cover(&mut photo).is_none());
        assert!(asks_code("Enter the CAPTCHA") && asks_code("验证码") && !asks_code("姓名"));
    }
}
