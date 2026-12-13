//! What a finished step told the loop (S-7): whether its result said anything new once the parts that change on
//! every run are taken out, and the progress class the step earns from that. The class is shadow data for now: it
//! is recorded on `tool.finished` and does not steer the loop yet.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::steps::Kind;

/// The result without what changes on every run: spacing, clock times, dates and durations.
pub fn normalize(text: &str) -> String {
    text.split_whitespace()
        .filter(|w| !volatile(w))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A fingerprint of the normalized result. It is only compared within one turn.
pub fn fingerprint(text: &str) -> u64 {
    let mut h = DefaultHasher::new();
    normalize(text).hash(&mut h);
    h.finish()
}

fn volatile(word: &str) -> bool {
    let w = word.trim_matches(|c: char| matches!(c, ',' | ';' | '(' | ')'));
    clock(w) || date(w) || duration(w)
}

fn has_digit(s: &str) -> bool {
    s.chars().any(|c| c.is_ascii_digit())
}

fn clock(w: &str) -> bool {
    w.contains(':')
        && has_digit(w)
        && w.chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ':' | '.' | 'T' | 'Z' | '+' | '-'))
}

fn date(w: &str) -> bool {
    let b = w.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            _ => c.is_ascii_digit(),
        })
}

fn duration(w: &str) -> bool {
    let num = w.strip_suffix("ms").or_else(|| w.strip_suffix('s'));
    num.is_some_and(|n| has_digit(n) && n.chars().all(|c| c.is_ascii_digit() || c == '.'))
}

/// The class of a finished step (S-7). `new` says whether its result was not seen earlier in the turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    Advanced,
    Exploring,
    NoProgress,
    Unknown,
    Failed,
}

impl Progress {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Advanced => "advanced",
            Self::Exploring => "exploring",
            Self::NoProgress => "no_progress",
            Self::Unknown => "unknown",
            Self::Failed => "failed",
        }
    }
}

/// The class of a step that ran with `outcome`, given whether its result is new.
pub fn progress(kind: Kind, outcome: &str, new: bool) -> Progress {
    match (outcome, kind, new) {
        ("failed" | "denied", _, _) => Progress::Failed,
        ("unknown" | "stopped", _, _) => Progress::Unknown,
        (_, Kind::Observe, true) => Progress::Exploring,
        (_, Kind::Act | Kind::Verify, true) | (_, Kind::Deliver, _) => Progress::Advanced,
        (_, _, false) => Progress::NoProgress,
    }
}

#[cfg(test)]
mod props_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_times_dates_and_durations_do_not_count_as_content() {
        assert_eq!(
            normalize("a 12:34:56 b 2026-12-13 c 12ms d 3.5s e 42"),
            "a b c d e 42"
        );
        assert_eq!(normalize("ID2026-12-13x 12:34"), "ID2026-12-13x");
    }

    // INV-prog-1
    #[test]
    fn the_same_text_with_other_spacing_or_clock_times_is_the_same_result() {
        assert_eq!(
            fingerprint("價格  100 \n 更新 12:00:01"),
            fingerprint("價格 100 更新 12:00:09")
        );
        assert_ne!(fingerprint("價格 100"), fingerprint("價格 101"));
    }

    // INV-prog-1
    #[test]
    fn a_look_that_is_new_explores_and_a_repeat_makes_no_progress() {
        assert_eq!(progress(Kind::Observe, "done", true), Progress::Exploring);
        assert_eq!(progress(Kind::Observe, "done", false), Progress::NoProgress);
        assert_eq!(progress(Kind::Act, "done", true), Progress::Advanced);
        assert_eq!(progress(Kind::Verify, "done", false), Progress::NoProgress);
        assert_eq!(progress(Kind::Act, "failed", true), Progress::Failed);
        assert_eq!(progress(Kind::Observe, "unknown", true), Progress::Unknown);
    }
}
