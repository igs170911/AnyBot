//! Finding `old_text` in a file (#291): as written; in a file with Windows
//! line ends (CRLF) with the model's plain line ends turned into them; and,
//! only when that finds exactly one place, with look-alike characters folded
//! (curly quotes, dashes, odd spaces, full-width letters). When nothing fits,
//! the line most like the first line of `old_text`, so the model can look.

use std::ops::Range;

/// Where `old_text` is and what to put there.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Located {
    /// Every place it is (byte ranges, in order), and the new text in the
    /// file's own line ends.
    Found {
        places: Vec<Range<usize>>,
        new: String,
    },
    /// Nowhere; the line most like it, if one is close (number from 1, text).
    Missing(Option<(usize, String)>),
}

/// Find `old` in `text`; `new` is what is to take its place.
pub(super) fn locate(text: &str, old: &str, new: &str) -> Located {
    let crlf = text.contains("\r\n") && !old.contains('\r');
    let (old, new) = if crlf {
        let lf = |s: &str| s.replace("\r\n", "\n").replace('\n', "\r\n");
        (lf(old), lf(new))
    } else {
        (old.to_owned(), new.to_owned())
    };
    let places: Vec<Range<usize>> = text
        .match_indices(&old)
        .map(|(i, m)| i..i + m.len())
        .collect();
    if !places.is_empty() {
        return Located::Found { places, new };
    }
    if let Some(place) = folded_once(text, &old) {
        return Located::Found {
            places: vec![place],
            new,
        };
    }
    Located::Missing(nearest(text, &old))
}

/// One character for its look-alike; every character stays one character,
/// so a place in the folded text is the same place in the real one.
fn fold_char(c: char) -> char {
    match c {
        '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}' | '\u{2032}' => '\'',
        '\u{201C}' | '\u{201D}' | '\u{201E}' | '\u{2033}' => '"',
        '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
        '\u{00A0}' | '\u{2007}' | '\u{202F}' | '\u{3000}' => ' ',
        '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
        other => other,
    }
}

fn fold(s: &str) -> String {
    s.chars().map(fold_char).collect()
}

/// The place of `old` in `text` once both are folded, if there is exactly one.
fn folded_once(text: &str, old: &str) -> Option<Range<usize>> {
    let (ft, fo) = (fold(text), fold(old));
    if fo.is_empty() {
        return None;
    }
    let mut hits = ft.match_indices(&fo).map(|(i, _)| i);
    let first = hits.next()?;
    if hits.next().is_some() {
        return None;
    }
    // from a byte of the folded text to the same character of the real one
    let start_char = ft[..first].chars().count();
    let len_chars = fo.chars().count();
    let mut idx = text.char_indices().map(|(i, _)| i).skip(start_char);
    let start = idx.next()?;
    let end = idx.nth(len_chars - 1).unwrap_or(text.len());
    Some(start..end)
}

/// The pairs of characters in `s`, for a rough likeness.
fn pairs(s: &str) -> Vec<(char, char)> {
    let c: Vec<char> = s.chars().collect();
    let mut p: Vec<(char, char)> = c.windows(2).map(|w| (w[0], w[1])).collect();
    p.sort_unstable();
    p
}

/// How alike two lines are, 0 to 1 (shared character pairs).
fn likeness(a: &[(char, char)], b: &[(char, char)]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let (mut i, mut j, mut shared) = (0, 0, 0usize);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Equal => {
                shared += 1;
                i += 1;
                j += 1;
            }
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    (2 * shared) as f64 / (a.len() + b.len()) as f64
}

/// Most lines looked at for the nearest one.
const MAX_LINES: usize = 50_000;
/// Longest part of a line compared or shown, in characters.
const LINE_CHARS: usize = 200;

/// The line of `text` most like the first line of `old` that has something on it.
fn nearest(text: &str, old: &str) -> Option<(usize, String)> {
    let want = old.lines().map(str::trim).find(|l| !l.is_empty())?;
    let want: String = want.chars().take(LINE_CHARS).collect();
    let wp = pairs(&want);
    let mut best: Option<(f64, usize, &str)> = None;
    for (i, line) in text.lines().enumerate().take(MAX_LINES) {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let cut: String = t.chars().take(LINE_CHARS).collect();
        let score = if fold(&cut) == fold(&want) {
            1.0
        } else {
            likeness(&wp, &pairs(&cut))
        };
        if best.is_none_or(|(b, _, _)| score > b) {
            best = Some((score, i + 1, line));
        }
    }
    let (_, n, line) = best.filter(|(s, _, _)| *s >= 0.5)?;
    let shown: String = line.trim_end().chars().take(LINE_CHARS).collect();
    Some((n, shown))
}

/// The line (from 1) byte `at` of `text` is on.
pub(super) fn line_of(text: &str, at: usize) -> usize {
    let bytes = &text.as_bytes()[..at.min(text.len())];
    bytes.iter().filter(|b| **b == b'\n').count() + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str, old: &str, new: &str) -> (Vec<Range<usize>>, String) {
        match locate(text, old, new) {
            Located::Found { places, new } => (places, new),
            Located::Missing(n) => panic!("missing, nearest {n:?}"),
        }
    }

    #[test]
    fn exact_text_is_found_everywhere_it_is() {
        let (p, n) = found("a b a", "a", "x");
        assert_eq!((p, n.as_str()), (vec![0..1, 4..5], "x"));
    }

    #[test]
    fn a_crlf_file_matches_plain_line_ends_and_keeps_its_own() {
        let text = "one\r\ntwo\r\nthree\r\n";
        let (p, n) = found(text, "one\ntwo\n", "1\n2\n");
        assert_eq!(p, vec![0..10]);
        assert_eq!(n, "1\r\n2\r\n");
    }

    #[test]
    fn look_alikes_are_forgiven_only_when_one_place_fits() {
        let text = "say \u{201C}hi\u{201D} \u{2014} ok\n";
        let (p, _) = found(text, "say \"hi\" - ok", "x");
        assert_eq!(&text[p[0].clone()], "say \u{201C}hi\u{201D} \u{2014} ok");
        let two = "\u{2018}a\u{2019}\n\u{2018}a\u{2019}\n";
        assert!(matches!(locate(two, "'a'", "b"), Located::Missing(_)));
        let wide = "x\u{FF08}1\u{FF09}y";
        let (p, _) = found(wide, "(1)", "z");
        assert_eq!(&wide[p[0].clone()], "\u{FF08}1\u{FF09}");
    }

    #[test]
    fn nothing_found_names_the_nearest_line() {
        let text = "fn main() {\n    let total = 1;\n}\n";
        let got = locate(text, "    let totl = 1;\n", "x");
        assert_eq!(
            got,
            Located::Missing(Some((2, "    let total = 1;".to_owned())))
        );
        assert_eq!(locate(text, "zzzz qqqq", "x"), Located::Missing(None));
    }

    #[test]
    fn lines_are_counted_from_one() {
        assert_eq!(line_of("a\nb\nc", 0), 1);
        assert_eq!(line_of("a\nb\nc", 2), 2);
        assert_eq!(line_of("a\nb\nc", 99), 3);
    }
}
