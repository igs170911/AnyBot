//! What counts as a change on a watched page: the lines that matter, and
//! which of them went away or are new.

use std::collections::HashMap;

use crate::words::without_ages;

/// Most characters of a page that are kept and compared.
const KEPT: usize = 200_000;

/// The lines of a page that count: all of them, or the ones with `words` and
/// the line after each (a price often stands under its name).
pub fn sees(page: &str, words: &str) -> Vec<String> {
    let mut left = KEPT;
    let lines: Vec<&str> = page
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take_while(|l| {
            let n = l.chars().count();
            let fits = n <= left;
            left = left.saturating_sub(n);
            fits
        })
        .collect();
    let want = words.trim().to_lowercase();
    let has = |i: usize| {
        lines
            .get(i)
            .is_some_and(|l| l.to_lowercase().contains(&want))
    };
    lines
        .iter()
        .enumerate()
        .filter(|(i, _)| want.is_empty() || has(*i) || (*i > 0 && has(i - 1)))
        .map(|(_, l)| (*l).to_owned())
        .collect()
}

/// The lines of `a` that `b` does not have as often, dates and ages aside.
fn only_in(a: &[String], b: &[String]) -> Vec<String> {
    let mut there: HashMap<String, usize> = HashMap::new();
    for l in b {
        *there.entry(without_ages(l)).or_default() += 1;
    }
    let mut out = Vec::new();
    for l in a {
        let key = without_ages(l);
        match there.get_mut(&key) {
            Some(n) if *n > 0 => *n -= 1,
            _ if key.is_empty() => {}
            _ => out.push(l.clone()),
        }
    }
    out
}

/// What went away and what is new between two looks; `None` when nothing
/// did. The order of the lines, dates and ages do not count.
pub(crate) fn changed(before: &[String], now: &[String]) -> Option<(Vec<String>, Vec<String>)> {
    let (gone, new) = (only_in(before, now), only_in(now, before));
    (!gone.is_empty() || !new.is_empty()).then_some((gone, new))
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn only_the_places_with_the_words_count() {
        let page = "Menu\n\n  Price \nNT$990\nIn stock\nprice history";
        assert_eq!(sees(page, " price "), ["Price", "NT$990", "price history"]);
        assert_eq!(sees(page, "").len(), 5);
        assert!(sees(page, "sold out").is_empty());
        assert!(sees(&"x".repeat(KEPT + 1), "").is_empty());
    }

    fn line() -> impl Strategy<Value = String> {
        prop_oneof!["[a-c]{1,3}", "NT\\$[1-9][0-9]{1,3}", "[1-9] minutes ago"]
    }

    proptest! {
        // INV-watch-1: the same lines in any order, or grown older, are no change
        #[test]
        fn a_page_that_only_moved_or_aged_did_not_change(
            (a, b) in proptest::collection::vec(line(), 0..12)
                .prop_flat_map(|v| (Just(v.clone()), Just(v).prop_shuffle())),
            age in 1u32..59,
        ) {
            let older: Vec<String> = b
                .iter()
                .map(|l| if l.ends_with("ago") { format!("{age} hours ago") } else { l.clone() })
                .collect();
            prop_assert_eq!(changed(&a, &older), None);
        }

        // INV-watch-1: a line added is found, and nothing else is
        #[test]
        fn a_new_line_is_the_only_change(
            a in proptest::collection::vec(line(), 0..12),
            at in 0usize..12,
        ) {
            let mut b = a.clone();
            b.insert(at.min(a.len()), "NEW price 5".into());
            prop_assert_eq!(changed(&a, &b), Some((vec![], vec!["NEW price 5".to_owned()])));
            prop_assert_eq!(changed(&b, &a), Some((vec!["NEW price 5".to_owned()], vec![])));
        }
    }
}
