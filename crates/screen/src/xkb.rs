//! The keyboard layout the Wayland virtual keyboard is given. One keyboard
//! serves the whole connection, with a full layout written once: every
//! printable ASCII character and the usual named keys each get a key of their
//! own. Anything else (Chinese, emoji) is typed through a short-lived second
//! keyboard whose layout holds just those characters (the way `wtype` does it).

use std::collections::HashMap;

/// The layout's name, so the compositor can show one instead of `error`.
const LAYOUT_NAME: &str = "AnyBot virtual keyboard";

/// Keys the user's own layout runs shortcuts on whatever is held: media, volume,
/// power, calculator, eject, F9, Print, the touchpad and mic-mute keys, Pause.
const BOUND_ALONE: [u32; 18] = [
    67, 99, 113, 114, 115, 116, 119, 140, 142, 161, 163, 164, 165, 190, 191, 192, 193, 194,
];

/// Keys with no name in the kernel's table (84, 112) or a rarely-used one (KPJPCOMMA 95, LINEFEED 101): Chromium
/// throws away a key it cannot name, so the letters d, o, r and `}` that sat on them never arrived (#514, tried on
/// Hyprland 12-05 by typing every printable character into a Chromium field).
const UNNAMED: [u32; 4] = [84, 95, 101, 112];

/// Keys that are modifiers or lock keys on a normal keyboard.
const MODIFIERS: [u32; 10] = [29, 42, 54, 56, 58, 69, 70, 97, 100, 125];

/// The evdev key codes the virtual keyboards use. Tried on a Hyprland desktop on
/// 12-04: keys above 195 never reached a program, so the pool stops there; keys
/// that run a shortcut without a modifier, and modifier keys, are left out. What
/// remains is far more than the ASCII set needs.
pub fn pool() -> Vec<u32> {
    (8..=195)
        .filter(|c| {
            !BOUND_ALONE.contains(c)
                && !UNNAMED.contains(c)
                && !MODIFIERS.contains(c)
                && *c != 126
                && *c != 127
        })
        .collect()
}

/// Every keysym the shared keyboard has a key for: printable ASCII and the named keys.
pub fn standard_syms() -> Vec<u32> {
    let mut v: Vec<u32> = (0x20..=0x7e).collect();
    // Return, Tab, BackSpace, Escape, Delete, Insert, Home, Left, Up, Right, Down, PageUp, PageDown, End
    v.extend([
        0xff0d, 0xff09, 0xff08, 0xff1b, 0xffff, 0xff63, 0xff50, 0xff51, 0xff52, 0xff53, 0xff54,
        0xff55, 0xff56, 0xff57,
    ]);
    // F1 to F12
    v.extend(0xffbe..=0xffc9);
    v
}

/// Which key makes which keysym, and the layout text that says so.
pub struct Layout {
    pub text: String,
    pub code_of: HashMap<u32, u32>,
}

/// A layout with one key per keysym, on the keys of [`pool`] in order. Keysyms
/// beyond the pool are left out (see [`chunks`]).
pub fn layout(syms: &[u32]) -> Layout {
    let mut codes = String::new();
    let mut symbols = String::new();
    let mut code_of = HashMap::new();
    for (sym, code) in syms.iter().zip(pool()) {
        let n = code + 8;
        codes.push_str(&format!("<K{n}> = {n};\n"));
        symbols.push_str(&format!("key <K{n}> {{[ 0x{sym:x} ]}};\n"));
        code_of.insert(*sym, code);
    }
    let text = format!(
        "xkb_keymap {{\n\
         xkb_keycodes \"anybot\" {{\nminimum = 8;\nmaximum = 255;\n{codes}}};\n\
         xkb_types \"anybot\" {{ include \"complete\" }};\n\
         xkb_compatibility \"anybot\" {{ include \"complete\" }};\n\
         xkb_symbols \"anybot\" {{\nname[Group1] = \"{LAYOUT_NAME}\";\n{symbols}}};\n\
         }};\n"
    );
    Layout { text, code_of }
}

/// Split a long text into parts that each use at most as many different keysyms as the pool has keys.
pub fn chunks(syms: &[u32]) -> Vec<&[u32]> {
    let max = pool().len();
    let mut out = Vec::new();
    let (mut start, mut seen) = (0, Vec::new());
    for (i, sym) in syms.iter().enumerate() {
        if !seen.contains(sym) {
            if seen.len() == max {
                out.push(&syms[start..i]);
                start = i;
                seen.clear();
            }
            seen.push(*sym);
        }
    }
    if start < syms.len() {
        out.push(&syms[start..]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_standard_set_fits_the_pool_with_room_to_spare() {
        assert!(standard_syms().len() + 20 < pool().len());
        let l = layout(&standard_syms());
        assert_eq!(l.code_of.len(), standard_syms().len());
        let mut codes: Vec<u32> = l.code_of.values().copied().collect();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), l.code_of.len(), "one key per keysym");
    }

    #[test]
    fn the_layout_has_all_four_parts_and_a_name() {
        let l = layout(&[0x61, 0xff0d]);
        for part in [
            "xkb_keycodes",
            "xkb_types",
            "xkb_compatibility",
            "xkb_symbols",
        ] {
            assert!(l.text.contains(part), "{part}");
        }
        assert!(l.text.contains("name[Group1]"));
        let a = l.code_of.get(&0x61).copied().unwrap_or(0);
        let n = a + 8;
        assert!(l.text.contains(&format!("<K{n}> = {n};")));
        assert!(l.text.contains(&format!("key <K{n}> {{[ 0x61 ]}};")));
    }

    #[test]
    fn a_long_text_is_cut_where_one_more_different_key_would_not_fit() {
        let max = pool().len();
        let syms: Vec<u32> = (0x4e00..0x4e00 + (max as u32 + 5)).collect();
        let sizes: Vec<usize> = chunks(&syms).iter().map(|c| c.len()).collect();
        assert_eq!(sizes, vec![max, 5]);
        assert_eq!(chunks(&vec![0x61; 1000]).len(), 1);
        assert!(chunks(&[]).is_empty());
    }

    #[test]
    fn no_key_is_one_a_shortcut_of_the_desktop_sits_on_alone() {
        let p = pool();
        for bad in [
            67, 99, 113, 114, 115, 116, 140, 161, 163, 164, 165, 190, 191, 192, 193,
        ] {
            assert!(!p.contains(&bad), "{bad}");
        }
        // no modifier or lock key, and nothing above what reaches a program
        for bad in [
            29, 42, 54, 56, 58, 97, 100, 125, 126, 196, 224, 84, 95, 101, 112,
        ] {
            assert!(!p.contains(&bad), "{bad}");
        }
        assert!(p.windows(2).all(|w| w[0] < w[1]));
    }
}
