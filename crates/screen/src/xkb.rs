//! The keyboard layout the Wayland virtual keyboard is given: one key per
//! keysym that is about to be typed, so any character can be sent whatever
//! the user's own layout is (the way `wtype` does it).

/// The evdev key codes the virtual keyboard uses, and nothing else. Tried on a
/// Hyprland desktop on 12-04: the first keys of a keyboard (Esc, digits, letters)
/// run the user's shortcuts (typing "abc" switched the workspace); keys above 195
/// never reach a program at all; and 190 to 194 are the mic-mute and touchpad keys
/// the desktop binds. What is left is F13 to F19 (183 to 189) and 195.
pub const SAFE_CODES: [u32; 8] = [183, 184, 185, 186, 187, 188, 189, 195];

/// The most different keys one layout holds.
const MAX_KEYS: usize = SAFE_CODES.len();

/// The XKB text of a layout where the key `SAFE_CODES[i]` makes `syms[i]`.
pub fn keymap_text(syms: &[u32]) -> String {
    let mut codes = String::new();
    let mut symbols = String::new();
    for (sym, code) in syms.iter().zip(SAFE_CODES) {
        let n = code + 8;
        codes.push_str(&format!("<K{n}> = {n};\n"));
        symbols.push_str(&format!("key <K{n}> {{[ 0x{sym:x} ]}};\n"));
    }
    format!(
        "xkb_keymap {{\n\
         xkb_keycodes \"anybot\" {{\nminimum = 8;\nmaximum = 255;\n{codes}}};\n\
         xkb_types \"anybot\" {{ include \"complete\" }};\n\
         xkb_compatibility \"anybot\" {{ include \"complete\" }};\n\
         xkb_symbols \"anybot\" {{\n{symbols}}};\n\
         }};\n"
    )
}

/// Split a long text into parts that each use at most [`SAFE_CODES`]`.len()` different keysyms.
pub fn chunks(syms: &[u32]) -> Vec<&[u32]> {
    let mut out = Vec::new();
    let (mut start, mut seen) = (0, Vec::new());
    for (i, sym) in syms.iter().enumerate() {
        if !seen.contains(sym) {
            if seen.len() == MAX_KEYS {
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
    fn each_keysym_gets_its_own_numbered_key() {
        let t = keymap_text(&[0x61, 0xff0d]);
        assert!(t.contains("<K191> = 191;") && t.contains("<K192> = 192;"));
        assert!(t.contains("key <K191> {[ 0x61 ]};"));
        assert!(t.contains("key <K192> {[ 0xff0d ]};"));
        assert!(t.starts_with("xkb_keymap {"));
    }

    #[test]
    fn a_long_text_is_cut_where_a_ninth_different_key_would_be_needed() {
        let syms: Vec<u32> = (0x61..0x61 + 20).collect();
        let sizes: Vec<usize> = chunks(&syms).iter().map(|c| c.len()).collect();
        assert_eq!(sizes, vec![8, 8, 4]);
        // repeated characters cost nothing
        let rep = vec![0x61; 100];
        assert_eq!(chunks(&rep).len(), 1);
        assert!(chunks(&[]).is_empty());
    }

    #[test]
    fn no_key_is_one_a_shortcut_of_the_desktop_would_sit_on() {
        // the first keys of a keyboard (Esc, digits, letters), the media keys and the brightness keys
        for bad in [
            1, 2, 3, 30, 57, 99, 113, 114, 115, 116, 140, 161, 163, 164, 165, 190, 191, 192, 193,
            196, 224,
        ] {
            assert!(!SAFE_CODES.contains(&bad), "{bad}");
        }
        let mut sorted = SAFE_CODES;
        sorted.sort_unstable();
        assert!(sorted.windows(2).all(|w| w[0] < w[1]));
    }
}
