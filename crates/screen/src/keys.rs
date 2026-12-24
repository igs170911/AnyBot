//! Key names and text as X keysyms and modifier masks: what both the
//! Wayland virtual keyboard and XTest are given, whichever desktop it is.

/// The modifier bits of a keyboard state (the same bits X and Wayland use).
pub const SHIFT: u32 = 1;
pub const CTRL: u32 = 4;
pub const ALT: u32 = 8;
pub const SUPER: u32 = 64;

/// One key with the modifiers held while it is pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Combo {
    pub mods: u32,
    pub keysym: u32,
}

/// The keysym of a character; `\n` is Return and `\t` is Tab.
pub fn keysym_of_char(c: char) -> u32 {
    match c {
        '\n' | '\r' => 0xff0d,
        '\t' => 0xff09,
        c if (c as u32) < 0x100 && (c as u32) >= 0x20 => c as u32,
        c => 0x0100_0000 + c as u32,
    }
}

/// The keysym of a key name such as `Return`, `PageDown` (`Page Down`, `page_down`), `f5` or `a`; a modifier's name is
/// its left key (`alt` alone opens a menu bar).
pub fn keysym_of_name(name: &str) -> Option<u32> {
    let mut lower = name.to_ascii_lowercase();
    if lower.chars().count() > 1 {
        lower.retain(|c| !matches!(c, ' ' | '_' | '-'));
    }
    let named = match lower.as_str() {
        "enter" | "return" => 0xff0d,
        "tab" => 0xff09,
        "esc" | "escape" => 0xff1b,
        "backspace" => 0xff08,
        "delete" | "del" => 0xffff,
        "insert" => 0xff63,
        "home" => 0xff50,
        "left" | "arrowleft" => 0xff51,
        "up" | "arrowup" => 0xff52,
        "right" | "arrowright" => 0xff53,
        "down" | "arrowdown" => 0xff54,
        "pageup" | "prior" | "pgup" => 0xff55,
        "pagedown" | "next" | "pgdn" | "pgdown" => 0xff56,
        "end" => 0xff57,
        "space" => 0x20,
        "plus" => '+' as u32,
        "minus" => '-' as u32,
        "equal" | "equals" => '=' as u32,
        "slash" => '/' as u32,
        "backslash" => '\\' as u32,
        "comma" => ',' as u32,
        "period" => '.' as u32,
        "semicolon" => ';' as u32,
        "super" | "meta" | "win" | "windows" | "cmd" | "command" => 0xffeb,
        "shift" => 0xffe1,
        "ctrl" | "control" => 0xffe3,
        "alt" | "option" | "opt" => 0xffe9,
        "capslock" => 0xffe5,
        "printscreen" | "print" | "prtsc" | "prtscn" => 0xff61,
        "menu" | "contextmenu" | "apps" => 0xff67,
        "pause" => 0xff13,
        _ => 0,
    };
    if named != 0 {
        return Some(named);
    }
    if let Some(n) = lower.strip_prefix('f').and_then(|n| n.parse::<u32>().ok())
        && (1..=24).contains(&n)
    {
        return Some(0xffbd + n);
    }
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => Some(keysym_of_char(c)),
        _ => None,
    }
}

/// The keysym of a key to hold down: a modifier (`ctrl`) by its left key, or any key [`keysym_of_name`] knows.
pub fn keysym_to_hold(name: &str) -> Option<u32> {
    match modifier_of(name) {
        Some(SHIFT) => Some(0xffe1),
        Some(CTRL) => Some(0xffe3),
        Some(ALT) => Some(0xffe9),
        Some(_) => Some(0xffeb),
        None => keysym_of_name(name),
    }
}

/// The modifier bit of a keysym [`keysym_to_hold`] gives for a modifier; 0 for any other key.
pub fn mod_of_keysym(keysym: u32) -> u32 {
    match keysym {
        0xffe1 => SHIFT,
        0xffe3 => CTRL,
        0xffe9 => ALT,
        0xffeb => SUPER,
        _ => 0,
    }
}

fn modifier_of(word: &str) -> Option<u32> {
    match word.to_ascii_lowercase().as_str() {
        "shift" => Some(SHIFT),
        "ctrl" | "control" => Some(CTRL),
        "alt" | "option" | "opt" => Some(ALT),
        "super" | "meta" | "cmd" | "command" | "win" | "windows" => Some(SUPER),
        _ => None,
    }
}

/// `ctrl+shift+Tab` (or `ctrl-shift-Tab`) as a combo, or `None` when a part is not a key we know. A capital letter
/// after ctrl, alt or cmd is the way shortcuts are written (`Ctrl+S`), not a shift: only `shift` holds that.
pub fn parse_combo(text: &str) -> Option<Combo> {
    let mut c = combo_as_written(text)?;
    if c.mods & (CTRL | ALT | SUPER) != 0
        && let Some(letter) = char::from_u32(c.keysym).filter(char::is_ascii_uppercase)
    {
        c.keysym = u32::from(letter.to_ascii_lowercase());
    }
    Some(c)
}

fn combo_as_written(text: &str) -> Option<Combo> {
    let trimmed = text.trim();
    if !trimmed.contains('+')
        && let Some((held, rest)) = trimmed.split_once('-')
        && let Some(held) = modifier_of(held.trim()).filter(|_| !rest.is_empty())
    {
        return combo_as_written(rest).map(|c| Combo {
            mods: c.mods | held,
            ..c
        });
    }
    if trimmed.is_empty() {
        return None;
    }
    if trimmed == "+" {
        return Some(Combo {
            mods: 0,
            keysym: '+' as u32,
        });
    }
    let (held_part, last) = if let Some(rest) = trimmed.strip_suffix('+') {
        // trailing '+' means the key itself is '+' (e.g. "ctrl++", "ctrl+shift++")
        let before = rest.trim_end().strip_suffix('+')?;
        (before.trim(), "+")
    } else if let Some((before, key)) = trimmed.rsplit_once('+') {
        (before.trim(), key.trim())
    } else {
        ("", trimmed)
    };
    let mut mods = 0;
    if !held_part.is_empty() {
        for m in held_part.split('+').map(str::trim) {
            mods |= modifier_of(m)?;
        }
    }
    let keysym = keysym_of_name(last)?;
    Some(Combo { mods, keysym })
}

/// The modifier bits a modifier name stands for (`ctrl`, `cmd`…), used for a click held with keys.
pub fn mods_of(names: &[String]) -> u32 {
    names
        .iter()
        .filter_map(|n| modifier_of(n))
        .fold(0, |a, b| a | b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_combo_has_modifiers_and_one_key() {
        assert_eq!(
            parse_combo("ctrl+s"),
            Some(Combo {
                mods: CTRL,
                keysym: 's' as u32
            })
        );
        assert_eq!(
            parse_combo("Ctrl+Shift+Tab"),
            Some(Combo {
                mods: CTRL | SHIFT,
                keysym: 0xff09
            })
        );
        assert_eq!(parse_combo("Return").map(|c| c.keysym), Some(0xff0d));
        assert_eq!(parse_combo("f5").map(|c| c.keysym), Some(0xffc2));
        assert_eq!(parse_combo("cmd+PageDown").map(|c| c.mods), Some(SUPER));
        assert_eq!(parse_combo("ctrl+nokey"), None);
        assert_eq!(parse_combo("bogus+a"), None);
    }

    #[test]
    fn text_is_latin1_unicode_or_a_control_key() {
        assert_eq!(keysym_of_char('a'), 0x61);
        assert_eq!(keysym_of_char('é'), 0xe9);
        assert_eq!(keysym_of_char('中'), 0x0100_0000 + 0x4e2d);
        assert_eq!(keysym_of_char('\n'), 0xff0d);
        assert_eq!(keysym_of_char('\t'), 0xff09);
    }

    #[test]
    fn modifier_names_make_a_mask() {
        let m = ["ctrl".to_owned(), "alt".to_owned(), "x".to_owned()];
        assert_eq!(mods_of(&m), CTRL | ALT);
    }

    #[test]
    fn a_key_to_hold_is_a_modifier_by_its_left_key_or_a_named_key() {
        for (name, mask) in [
            ("shift", SHIFT),
            ("ctrl", CTRL),
            ("alt", ALT),
            ("meta", SUPER),
        ] {
            let sym = keysym_to_hold(name).unwrap_or_default();
            assert_eq!(mod_of_keysym(sym), mask, "{name}");
        }
        assert_eq!(keysym_to_hold("ArrowLeft"), Some(0xff51));
        assert_eq!(mod_of_keysym(0xff51), 0);
        assert_eq!(keysym_to_hold("nokey"), None);
    }

    #[test]
    fn plus_punctuation_and_super_combos_parse() {
        assert_eq!(
            parse_combo("+"),
            Some(Combo {
                mods: 0,
                keysym: '+' as u32
            })
        );
        assert_eq!(
            parse_combo("ctrl++"),
            Some(Combo {
                mods: CTRL,
                keysym: '+' as u32
            })
        );
        assert_eq!(
            parse_combo("ctrl+shift++"),
            Some(Combo {
                mods: CTRL | SHIFT,
                keysym: '+' as u32
            })
        );
        assert_eq!(
            parse_combo("ctrl+plus"),
            Some(Combo {
                mods: CTRL,
                keysym: '+' as u32
            })
        );
        assert_eq!(
            parse_combo("ctrl+minus"),
            Some(Combo {
                mods: CTRL,
                keysym: '-' as u32
            })
        );
        assert_eq!(
            parse_combo("super"),
            Some(Combo {
                mods: 0,
                keysym: 0xffeb
            })
        );
        assert_eq!(parse_combo("f24").map(|c| c.keysym), Some(0xffd5));
        assert_eq!(parse_combo("ctrl+"), None);
        assert_eq!(parse_combo(""), None);
    }

    #[test]
    fn keys_are_known_by_the_ways_people_write_them() {
        let same = |a: &str, b: &str| assert_eq!(parse_combo(a), parse_combo(b), "{a} is {b}");
        for (a, b) in [
            ("Ctrl+S", "ctrl+s"),
            ("Ctrl+Shift+S", "ctrl+shift+s"),
            ("ctrl-s", "ctrl+s"),
            ("Ctrl-Shift-Tab", "ctrl+shift+tab"),
            ("ctrl--", "ctrl+minus"),
            ("Page Down", "pagedown"),
            ("page_up", "pageup"),
            ("Print Screen", "print"),
        ] {
            assert!(parse_combo(a).is_some(), "{a}");
            same(a, b);
        }
        assert_eq!(parse_combo("alt").map(|c| c.keysym), Some(0xffe9));
        assert_eq!(parse_combo("-").map(|c| c.keysym), Some(u32::from('-')));
        assert_eq!(parse_combo("S").map(|c| c.keysym), Some(u32::from('S')));
        assert_eq!(parse_combo("not-a-key"), None);
    }

    proptest::proptest! {
        #[test]
        fn any_printable_non_space_ascii_and_modifier_subset_parses(
            c in 0x21u8..=0x7eu8,
            shift in proptest::bool::ANY,
            ctrl in proptest::bool::ANY,
            alt in proptest::bool::ANY,
            sup in proptest::bool::ANY,
        ) {
            let ch = char::from(c);
            let mut parts = Vec::new();
            let mut expected = 0u32;
            if shift {
                parts.push("shift");
                expected |= SHIFT;
            }
            if ctrl {
                parts.push("ctrl");
                expected |= CTRL;
            }
            if alt {
                parts.push("alt");
                expected |= ALT;
            }
            if sup {
                parts.push("super");
                expected |= SUPER;
            }
            let key = ch.to_string();
            parts.push(&key);
            let combo = parts.join("+");
            proptest::prop_assert_eq!(
                parse_combo(&combo),
                Some(Combo {
                    mods: expected,
                    // a shortcut is the same written with a capital letter: only `shift` is a shift
                    keysym: if ctrl || alt || sup { u32::from(c.to_ascii_lowercase()) } else { u32::from(c) },
                })
            );
        }

        #[test]
        fn function_keys_f1_through_f24_are_contiguous_keysyms(n in 1u32..=24u32) {
            proptest::prop_assert_eq!(
                parse_combo(&format!("f{n}")),
                Some(Combo {
                    mods: 0,
                    keysym: 0xffbd + n,
                })
            );
        }
    }
}
