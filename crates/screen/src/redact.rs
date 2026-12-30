//! Covering card numbers and one-time codes before anything of the screen
//! leaves the machine (FR-scr-4, NFR-scr-4): in the elements' text and as
//! black blocks on the picture.

use crate::backend::{Element, Rect, Shot};

/// What replaces a number in text.
pub const BLOCK: &str = "████";

/// Words that say a number nearby is a one-time code.
const OTP_WORDS: &[&str] = &[
    crate::words::OTP_ZH,
    crate::words::OTP_CN,
    "otp",
    "verification code",
    "security code",
    "one-time",
    "passcode",
];

/// How far from a word a code may be and still be its code, in screen pixels.
const NEAR: i32 = 400;

/// A run of digits and the byte range it covers; spaces and dashes between digits belong to it.
fn runs(text: &str) -> Vec<(usize, usize, usize, bool)> {
    // (start, end, digit count, had a separator)
    let mut out = Vec::new();
    let mut cur: Option<(usize, usize, usize, bool)> = None;
    let mut pending_sep: Option<usize> = None;
    for (i, c) in text.char_indices() {
        if c.is_ascii_digit() {
            cur = Some(match cur.take() {
                Some((s, _, n, sep)) => (s, i + 1, n + 1, sep || pending_sep.is_some()),
                None => (i, i + 1, 1, false),
            });
            pending_sep = None;
        } else if (c == ' ' || c == '-') && cur.is_some() && pending_sep.is_none() {
            pending_sep = Some(i);
        } else {
            out.extend(cur.take());
            pending_sep = None;
        }
    }
    out.extend(cur);
    out
}

fn has_otp_word(text: &str) -> bool {
    let low = text.to_lowercase();
    OTP_WORDS.iter().any(|w| low.contains(w))
}

/// Whether `text` holds a card number (13 to 19 digits, spaces and dashes allowed between).
pub fn has_card(text: &str) -> bool {
    runs(text).iter().any(|(_, _, n, _)| (13..=19).contains(n))
}

/// `text` with every card number covered, and every 6 to 8 digit code when `code_word` says it is one.
pub fn cover(text: &str, code_word: bool) -> String {
    let mut out = String::new();
    let mut at = 0;
    for (s, e, n, sep) in runs(text) {
        let card = (13..=19).contains(&n);
        let code = code_word && (6..=8).contains(&n) && !sep;
        if card || code {
            out.push_str(&text[at..s]);
            out.push_str(BLOCK);
            at = e;
        }
    }
    out.push_str(&text[at..]);
    out
}

/// A code with no word in its own text: the number alone, 6 to 8 digits.
fn bare_code(text: &str) -> bool {
    let t = text.trim();
    (6..=8).contains(&t.len()) && t.chars().all(|c| c.is_ascii_digit())
}

fn near(a: Rect, b: Rect) -> bool {
    let rows = a.y < b.y + b.h && b.y < a.y + a.h;
    let dx = (a.x - (b.x + b.w)).max(b.x - (a.x + a.w)).max(0);
    let dy = (a.y - (b.y + b.h)).max(b.y - (a.y + a.h)).max(0);
    (rows && dx <= NEAR) || (dy <= a.h.max(b.h) * 2 && dx <= NEAR / 2)
}

/// What a password field is said to hold: never its text, even when the screen reads it out.
pub const PASSWORD_SHOWN: &str = "••••••••";

fn texts(e: &Element) -> [&str; 2] {
    [&e.name, &e.value]
}

/// Cover what has to be covered in `shot`; how many elements it was.
pub fn mask(shot: &mut Shot) -> usize {
    let words: Vec<Rect> = shot
        .elements
        .iter()
        .filter(|e| texts(e).iter().any(|t| has_otp_word(t)))
        .map(|e| e.rect)
        .collect();
    let mut covered = 0;
    let Shot {
        frame, elements, ..
    } = shot;
    for e in elements.iter_mut() {
        // a password typed from the vault is never read back to the model (FR-sec-13)
        if e.role.to_lowercase().contains("password") && !e.value.is_empty() {
            e.value = PASSWORD_SHOWN.to_owned();
        }
        let own_word = texts(e).iter().any(|t| has_otp_word(t));
        let beside = words.iter().any(|w| near(*w, e.rect) && *w != e.rect);
        let hit = texts(e).iter().any(|t| {
            let longest = runs(t).iter().map(|r| r.2).max().unwrap_or(0);
            let code = (6..=8).contains(&longest) && (own_word || (beside && bare_code(t)));
            has_card(t) || code
        });
        if !hit {
            continue;
        }
        let code_word = own_word || beside;
        e.name = cover(&e.name, code_word);
        let covered_value = cover(&e.value, code_word);
        if covered_value != e.value && e.whole.is_empty() {
            e.whole = std::mem::take(&mut e.value);
        }
        e.value = covered_value;
        frame.fill(e.rect, [0, 0, 0, 255]);
        covered += 1;
    }
    covered
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::App;
    use crate::frame::Frame;

    // FR-sec-13
    #[test]
    fn a_password_fields_text_is_never_read_out() {
        let field = |role: &str, value: &str| Element {
            role: role.into(),
            value: value.into(),
            ..el("p", "Password", 10, 10)
        };
        let mut s = shot(vec![
            field("password text", "hunter2"),
            field("entry", "hello"),
        ]);
        mask(&mut s);
        assert_eq!(s.elements[0].value, PASSWORD_SHOWN);
        assert_eq!(s.elements[1].value, "hello");
    }

    fn el(key: &str, name: &str, x: i32, y: i32) -> Element {
        Element {
            key: key.into(),
            role: "text".into(),
            name: name.into(),
            rect: Rect {
                x,
                y,
                w: 100,
                h: 20,
            },
            ..Element::default()
        }
    }

    fn shot(elements: Vec<Element>) -> Shot {
        Shot {
            frame: Frame::new(800, 600, [255; 4]),
            elements,
            front: App::default(),
        }
    }

    #[test]
    fn card_numbers_of_13_to_19_digits_are_found_with_spaces_and_dashes() {
        assert!(has_card("4111 1111 1111 1111"));
        assert!(has_card("card 4111-1111-1111-1111 end"));
        assert!(has_card("4111111111111"));
        assert!(!has_card("411111111111"));
        assert!(!has_card("12345678901234567890"));
        assert!(!has_card("2024-12-04 10:30"));
        assert_eq!(
            cover("card 4111 1111 1111 1111 end", false),
            format!("card {BLOCK} end")
        );
    }

    #[test]
    fn a_code_is_covered_only_when_a_word_says_it_is_one() {
        assert_eq!(
            cover("verification code 123456", true),
            format!("verification code {BLOCK}")
        );
        assert_eq!(cover("123456", false), "123456");
        assert_eq!(cover("OTP: 12345678 ok", true), format!("OTP: {BLOCK} ok"));
        assert_eq!(cover("12345", true), "12345");
        assert_eq!(cover("123456789", true), "123456789");
    }

    // FR-scr-4, NFR-scr-4
    #[test]
    fn a_card_number_is_gone_from_the_text_and_black_in_the_picture() {
        let mut s = shot(vec![
            el("a", "4111 1111 1111 1111", 10, 10),
            el("b", "Save", 300, 300),
        ]);
        assert_eq!(mask(&mut s), 1);
        assert_eq!(s.elements[0].name, BLOCK);
        assert_eq!(s.elements[1].name, "Save");
        assert_eq!(
            &s.frame.rgba[(10 * 800 + 10) * 4..(10 * 800 + 10) * 4 + 4],
            &[0, 0, 0, 255]
        );
        assert_eq!(
            &s.frame.rgba[(300 * 800 + 300) * 4..(300 * 800 + 300) * 4 + 3],
            &[255; 3]
        );
    }

    // FR-scr-4
    #[test]
    fn a_number_next_to_the_word_for_a_code_is_covered_and_one_far_away_is_not() {
        let mut s = shot(vec![
            el("w", "OTP code", 10, 100),
            el("n", "654321", 120, 100),
            el("far", "654321", 10, 500),
        ]);
        assert_eq!(mask(&mut s), 1);
        assert_eq!(s.elements[1].name, BLOCK);
        assert_eq!(s.elements[2].name, "654321");
        assert_eq!(s.elements[0].name, "OTP code");
    }

    #[test]
    fn a_field_value_is_covered_too() {
        let mut e = el("f", "OTP", 10, 10);
        e.value = "123456".into();
        let mut s = shot(vec![e]);
        assert_eq!(mask(&mut s), 1);
        assert_eq!(s.elements[0].value, BLOCK);
    }
}
