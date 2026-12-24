//! A key of the person as the two `Input.dispatchKeyEvent` calls CDP wants (down and up).

use serde_json::{Value, json};

/// The Windows virtual key code of a key name or character; CDP needs it for keys that edit or move (Backspace, arrows…).
fn virtual_code(key: &str) -> u32 {
    let named = match key {
        "Backspace" => 8,
        "Tab" => 9,
        "Enter" => 13,
        "Escape" => 27,
        " " => 32,
        "PageUp" => 33,
        "PageDown" => 34,
        "End" => 35,
        "Home" => 36,
        "ArrowLeft" => 37,
        "ArrowUp" => 38,
        "ArrowRight" => 39,
        "ArrowDown" => 40,
        "Insert" => 45,
        "Delete" => 46,
        _ => 0,
    };
    if named != 0 {
        return named;
    }
    if let Some(n) = key.strip_prefix('F').and_then(|n| n.parse::<u32>().ok())
        && (1..=12).contains(&n)
    {
        return 111 + n;
    }
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_alphanumeric() => c.to_ascii_uppercase() as u32,
        _ => 0,
    }
}

/// The editing command a shortcut stands for, which a page does not get from key events alone.
fn command(key: &str, mods: u32) -> Option<&'static str> {
    // ctrl (2) or meta (4)
    if mods & 6 == 0 || mods & 1 != 0 {
        return None;
    }
    let shift = mods & 8 != 0;
    match key.to_ascii_lowercase().as_str() {
        "a" => Some("selectAll"),
        "c" => Some("copy"),
        "x" => Some("cut"),
        "v" => Some("paste"),
        "z" if shift => Some("redo"),
        "z" => Some("undo"),
        "y" => Some("redo"),
        _ => None,
    }
}

/// The key down and the key up for `key` (a DOM `key`) with the modifiers `mods` (CDP bits) held.
pub(super) fn events(key: &str, mods: u32) -> (Value, Value) {
    let typed = key.chars().count() == 1 && mods & 7 == 0;
    let text = match key {
        "Enter" => "\r",
        _ if typed => key,
        _ => "",
    };
    let code = virtual_code(key);
    let mut down = json!({
        "type": if text.is_empty() { "rawKeyDown" } else { "keyDown" },
        "key": key, "text": text, "modifiers": mods, "windowsVirtualKeyCode": code,
    });
    if let Some(c) = command(key, mods) {
        down["commands"] = json!([c]);
    }
    let up =
        json!({ "type": "keyUp", "key": key, "modifiers": mods, "windowsVirtualKeyCode": code });
    (down, up)
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-br-14
    #[test]
    fn a_letter_types_and_an_arrow_or_a_shortcut_does_not() {
        let (down, up) = events("a", 0);
        assert_eq!(
            (down["type"].as_str(), down["text"].as_str()),
            (Some("keyDown"), Some("a"))
        );
        assert_eq!(up["type"], "keyUp");
        let (arrow, _) = events("ArrowLeft", 0);
        assert_eq!(arrow["type"], "rawKeyDown");
        assert_eq!(arrow["windowsVirtualKeyCode"], 37);
        let (enter, _) = events("Enter", 0);
        assert_eq!(enter["text"], "\r");
        let (copy, _) = events("c", 2);
        assert_eq!(
            (copy["type"].as_str(), copy["text"].as_str()),
            (Some("rawKeyDown"), Some(""))
        );
        assert_eq!(copy["commands"], json!(["copy"]));
        assert_eq!(copy["windowsVirtualKeyCode"], 67);
        let (redo, _) = events("z", 2 | 8);
        assert_eq!(redo["commands"], json!(["redo"]));
        let (f5, _) = events("F5", 0);
        assert_eq!(f5["windowsVirtualKeyCode"], 116);
        let (shifted, _) = events("A", 8);
        assert_eq!(shifted["text"], "A");
    }

    // FR-br-14
    #[test]
    fn undo_and_redo_reach_the_page_and_an_unknown_key_has_no_code() {
        for (key, mods, want) in [("z", 2, "undo"), ("y", 2, "redo"), ("Z", 4 | 8, "redo")] {
            assert_eq!(events(key, mods).0["commands"], json!([want]), "{key}");
        }
        // a letter that stands for nothing, and one with alt held, are only keys
        for (key, mods) in [("q", 2), ("z", 1 | 2), ("z", 0)] {
            assert!(
                events(key, mods).0.get("commands").is_none(),
                "{key} {mods}"
            );
        }
        assert_eq!(events("F13", 0).0["windowsVirtualKeyCode"], 0);
    }
}
