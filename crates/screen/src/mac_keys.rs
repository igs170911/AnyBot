//! The keys of a Mac keyboard (ANSI virtual key codes) for X keysyms: which key to press, and
//! whether shift goes with it (`!` is shift and `1`).

pub const RETURN: u16 = 0x24;
pub const TAB: u16 = 0x30;

/// Letters a..z.
const LETTERS: [u16; 26] = [
    0x00, 0x0B, 0x08, 0x02, 0x0E, 0x03, 0x05, 0x04, 0x22, 0x26, 0x28, 0x25, 0x2E, 0x2D, 0x1F, 0x23,
    0x0C, 0x0F, 0x01, 0x11, 0x20, 0x09, 0x0D, 0x07, 0x10, 0x06,
];
/// Digits 0..9.
const DIGITS: [u16; 10] = [0x1D, 0x12, 0x13, 0x14, 0x15, 0x17, 0x16, 0x1A, 0x1C, 0x19];
/// F1..F12.
const F_KEYS: [u16; 12] = [
    0x7A, 0x78, 0x63, 0x76, 0x60, 0x61, 0x62, 0x64, 0x65, 0x6D, 0x67, 0x6F,
];

/// The character a shifted symbol is typed with (US layout).
fn unshifted(c: char) -> Option<char> {
    const PAIRS: &[(char, char)] = &[
        ('!', '1'),
        ('@', '2'),
        ('#', '3'),
        ('$', '4'),
        ('%', '5'),
        ('^', '6'),
        ('&', '7'),
        ('*', '8'),
        ('(', '9'),
        (')', '0'),
        ('_', '-'),
        ('+', '='),
        ('{', '['),
        ('}', ']'),
        ('|', '\\'),
        (':', ';'),
        ('"', '\''),
        ('<', ','),
        ('>', '.'),
        ('?', '/'),
        ('~', '`'),
    ];
    PAIRS.iter().find(|(s, _)| *s == c).map(|(_, b)| *b)
}

fn plain(c: char) -> Option<u16> {
    let code = match c {
        'a'..='z' => LETTERS[(c as u8 - b'a') as usize],
        '0'..='9' => DIGITS[(c as u8 - b'0') as usize],
        ' ' => 0x31,
        '-' => 0x1B,
        '=' => 0x18,
        '[' => 0x21,
        ']' => 0x1E,
        '\\' => 0x2A,
        ';' => 0x29,
        '\'' => 0x27,
        ',' => 0x2B,
        '.' => 0x2F,
        '/' => 0x2C,
        '`' => 0x32,
        _ => return None,
    };
    Some(code)
}

fn named(keysym: u32) -> Option<u16> {
    let code = match keysym {
        0xff0d => RETURN,
        0xff09 => TAB,
        0xff1b => 0x35,
        0xff08 => 0x33,
        0xffff => 0x75,
        0xff63 => 0x72,
        0xff50 => 0x73,
        0xff57 => 0x77,
        0xff55 => 0x74,
        0xff56 => 0x79,
        0xff51 => 0x7B,
        0xff53 => 0x7C,
        0xff52 => 0x7E,
        0xff54 => 0x7D,
        0xffbe..=0xffc9 => F_KEYS[(keysym - 0xffbe) as usize],
        _ => return None,
    };
    Some(code)
}

/// The key for a keysym and whether shift is pressed with it; `None` for a character with no key here.
pub fn code_of(keysym: u32) -> Option<(u16, bool)> {
    if let Some(code) = named(keysym) {
        return Some((code, false));
    }
    let c = char::from_u32(keysym).filter(char::is_ascii)?;
    if c.is_ascii_uppercase() {
        return plain(c.to_ascii_lowercase()).map(|k| (k, true));
    }
    if let Some(k) = plain(c) {
        return Some((k, false));
    }
    plain(unshifted(c)?).map(|k| (k, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::{keysym_of_char, keysym_of_name};

    #[test]
    fn keys_and_their_shift_are_the_ones_on_a_mac_keyboard() {
        let of = |name: &str| keysym_of_name(name).and_then(code_of);
        assert_eq!(of("a"), Some((0x00, false)));
        assert_eq!(of("c"), Some((0x08, false)));
        assert_eq!(of("v"), Some((0x09, false)));
        assert_eq!(of("A"), Some((0x00, true)));
        assert_eq!(of("1"), Some((0x12, false)));
        assert_eq!(of("!"), Some((0x12, true)));
        assert_eq!(of("?"), Some((0x2C, true)));
        assert_eq!(of("Enter"), Some((RETURN, false)));
        assert_eq!(of("Escape"), Some((0x35, false)));
        assert_eq!(of("ArrowLeft"), Some((0x7B, false)));
        assert_eq!(of("PageDown"), Some((0x79, false)));
        assert_eq!(of("f1"), Some((0x7A, false)));
        assert_eq!(of("f12"), Some((0x6F, false)));
        assert_eq!(of("space"), Some((0x31, false)));
        // no key of its own: typed as the character
        assert_eq!(code_of(keysym_of_char('你')), None);
        assert_eq!(code_of(keysym_of_char('é')), None);
    }

    #[test]
    fn every_symbol_key_and_its_shifted_twin_share_a_key() {
        let key = |c: char| code_of(keysym_of_char(c));
        let pairs = [
            ('-', '_', 0x1B),
            ('=', '+', 0x18),
            ('[', '{', 0x21),
            (']', '}', 0x1E),
            ('\\', '|', 0x2A),
            (';', ':', 0x29),
            ('\'', '"', 0x27),
            (',', '<', 0x2B),
            ('.', '>', 0x2F),
            ('/', '?', 0x2C),
            ('`', '~', 0x32),
        ];
        for (plain, shifted, code) in pairs {
            assert_eq!(key(plain), Some((code, false)), "{plain}");
            assert_eq!(key(shifted), Some((code, true)), "{shifted}");
        }
        // the digits' symbols
        for (i, c) in ")!@#$%^&*(".chars().enumerate() {
            assert_eq!(key(c), Some((DIGITS[i], true)), "{c}");
        }
    }

    #[test]
    fn the_keys_without_a_character_have_their_own_codes() {
        let named = [
            (0xff0d, RETURN),
            (0xff09, TAB),
            (0xff1b, 0x35),
            (0xff08, 0x33),
            (0xffff, 0x75),
            (0xff63, 0x72),
            (0xff50, 0x73),
            (0xff57, 0x77),
            (0xff55, 0x74),
            (0xff56, 0x79),
            (0xff51, 0x7B),
            (0xff53, 0x7C),
            (0xff52, 0x7E),
            (0xff54, 0x7D),
        ];
        for (keysym, code) in named {
            assert_eq!(code_of(keysym), Some((code, false)), "{keysym:#x}");
        }
        for (i, code) in F_KEYS.iter().enumerate() {
            let keysym = 0xffbe + u32::try_from(i).unwrap();
            assert_eq!(code_of(keysym), Some((*code, false)));
        }
        // a keysym that is neither a named key nor a character (F13)
        assert_eq!(code_of(0xffca), None);
    }
}
