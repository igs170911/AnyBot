//! Typing a text: characters no key makes are bound to spare keys all at once, before the first is pressed.

use std::thread::sleep;
use std::time::{Duration, Instant};

use x11rb::protocol::xproto::{ConnectionExt as _, GetKeyboardMappingReply, Keycode};

use super::{X11, failed};
use crate::backend::Result;
use crate::keys::keysym_of_char;

/// How long the program gets to hear of the keys bound for a text, before the first is pressed.
const BIND_REST: Duration = Duration::from_millis(150);
/// Between two characters that were bound.
const CHAR_GAP: Duration = Duration::from_millis(50);
/// After the last character, before the keys are given back (a program still reading the map would find nothing).
const TAIL_REST: Duration = Duration::from_millis(300);

/// The keys nothing is bound to (a row of all zeros), by keycode.
pub(super) fn spare_keys(map: &GetKeyboardMappingReply, first: Keycode) -> Vec<Keycode> {
    let per = usize::from(map.keysyms_per_keycode).max(1);
    map.keysyms
        .chunks(per)
        .enumerate()
        .filter(|(_, r)| r.iter().all(|&s| s == 0))
        .filter_map(|(i, _)| Keycode::try_from(i).ok()?.checked_add(first))
        .collect()
}

/// The keysyms of `text` no key makes, each once, in order of first use.
pub(super) fn missing_syms(map: &GetKeyboardMappingReply, first: Keycode, text: &str) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    for sym in text.chars().map(keysym_of_char) {
        if super::find(map, first, sym).is_none() && !out.contains(&sym) {
            out.push(sym);
        }
    }
    out
}

impl X11 {
    /// Type `text` (the caller holds the input lock).
    ///
    /// A character on no key used to be bound to a spare key for its own press and given back at once. LibreOffice
    /// Writer, typed into right after it started, then dropped most of the characters after the first (measured:
    /// 20 of 20 four-character Chinese headings wrong, 40 of 80 characters lost): it reads the map when it hears
    /// of a change, and by then the key was already another character or none. Here every character that needs a
    /// spare key gets its own, they are all bound and announced first, and given back after the last press.
    pub(super) fn type_all(&self, text: &str) -> Result<()> {
        let keyboard = self.map()?;
        let missing = missing_syms(&keyboard.0, keyboard.1, text);
        let spares = spare_keys(&keyboard.0, keyboard.1);
        if missing.is_empty() || missing.len() > spares.len() {
            return self.type_each(&keyboard, text, Duration::ZERO);
        }
        let per = keyboard.0.keysyms_per_keycode.max(1);
        let bound: Vec<Keycode> = spares.into_iter().take(missing.len()).collect();
        for (key, sym) in bound.iter().zip(&missing) {
            self.conn
                .change_keyboard_mapping(1, *key, per, &vec![*sym; usize::from(per)])
                .map_err(failed)?;
        }
        self.sync()?;
        sleep(BIND_REST);
        let typed = self
            .map()
            .and_then(|keyboard| self.type_each(&keyboard, text, CHAR_GAP));
        sleep(TAIL_REST);
        let given_back = self.give_back(&bound, per);
        typed.and(given_back)
    }

    fn give_back(&self, keys: &[Keycode], per: u8) -> Result<()> {
        for key in keys {
            self.conn
                .change_keyboard_mapping(1, *key, per, &vec![0u32; usize::from(per)])
                .map_err(failed)?;
        }
        self.sync()
    }

    /// Press each character in turn, `gap` after those that were bound.
    fn type_each(
        &self,
        keyboard: &(GetKeyboardMappingReply, Keycode),
        text: &str,
        gap: Duration,
    ) -> Result<()> {
        let began = Instant::now();
        let of = text.chars().count();
        for (done, c) in text.chars().enumerate() {
            self.stop_for_person(began, done, of)?;
            self.press_sym_on(keyboard, keysym_of_char(c), &[])?;
            if !gap.is_zero() && !c.is_ascii() {
                sleep(gap);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(per: u8, syms: Vec<u32>) -> GetKeyboardMappingReply {
        GetKeyboardMappingReply {
            keysyms_per_keycode: per,
            sequence: 0,
            keysyms: syms,
        }
    }

    #[test]
    fn only_the_keysyms_no_key_makes_are_missing_each_once() {
        let m = map(2, vec![0x61, 0x41, 0, 0, 0, 0]);
        let (ping, ce) = (keysym_of_char('\u{8a55}'), keysym_of_char('\u{6e2c}'));
        assert_eq!(
            missing_syms(&m, 8, "a\u{8a55}\u{8a55}\u{6e2c}A"),
            vec![ping, ce]
        );
        assert!(missing_syms(&m, 8, "aaA").is_empty());
    }

    #[test]
    fn spare_keys_are_the_rows_of_zeros_with_their_keycodes() {
        let m = map(2, vec![0x61, 0x41, 0, 0, 0x62, 0, 0, 0]);
        assert_eq!(spare_keys(&m, 8), vec![9, 11]);
    }
}
