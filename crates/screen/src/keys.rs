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

/// The keysym of a key name such as `Return`, `PageDown`, `f5` or `a`.
pub fn keysym_of_name(name: &str) -> Option<u32> {
    let lower = name.to_ascii_lowercase();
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
        "pageup" | "page_up" | "prior" => 0xff55,
        "pagedown" | "page_down" | "next" => 0xff56,
        "end" => 0xff57,
        "space" => 0x20,
        _ => 0,
    };
    if named != 0 {
        return Some(named);
    }
    if let Some(n) = lower.strip_prefix('f').and_then(|n| n.parse::<u32>().ok())
        && (1..=12).contains(&n)
    {
        return Some(0xffbd + n);
    }
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => Some(keysym_of_char(c)),
        _ => None,
    }
}

fn modifier_of(word: &str) -> Option<u32> {
    match word.to_ascii_lowercase().as_str() {
        "shift" => Some(SHIFT),
        "ctrl" | "control" => Some(CTRL),
        "alt" | "option" | "opt" => Some(ALT),
        "super" | "meta" | "cmd" | "command" | "win" => Some(SUPER),
        _ => None,
    }
}

/// `ctrl+shift+Tab` as a combo, or `None` when a part is not a key we know.
pub fn parse_combo(text: &str) -> Option<Combo> {
    let mut mods = 0;
    let parts: Vec<&str> = text.split('+').map(str::trim).collect();
    let (last, held) = parts.split_last()?;
    for m in held {
        mods |= modifier_of(m)?;
    }
    // a lone modifier name ("shift") is a key on its own only for the keys that have a keysym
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
}
