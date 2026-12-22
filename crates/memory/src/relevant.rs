//! Which chunks a search found are worth telling with a message nobody asked to look up: a short 「可以」 or "ok" is in many notes and is about none of them.

use std::collections::HashSet;

use crate::search::{Found, Why};
use crate::text;

/// Words of the message in a chunk that say enough by themselves, however the meaning compares.
const ENOUGH_WORDS: usize = 6;
/// Fewest letters of a name written with capitals or digits (`LDL`, `YubiKey`, `RAV4`).
const NAME_CHARS: usize = 3;

/// The chunks of `found` that are about `message`, and the ones that came along their links.
///
/// `unrelated_below` is where the model in use puts a question and a text with nothing in common
/// ([`anybot_tools::Embedder::unrelated_below`]). A chunk that only shares words with the message
/// has to be above it too. Without that measure (no model yet, a model nobody measured, a chunk
/// with no vector yet) the words decide alone, as before there was a model.
pub fn about(message: &str, mut found: Vec<Found>, unrelated_below: Option<f32>) -> Vec<Found> {
    let Some(floor) = unrelated_below.map(f64::from) else {
        return found;
    };
    let terms: HashSet<String> = text::query_terms(message).into_iter().collect();
    found.retain(|f| {
        f.why.via.is_some() || { tells(&f.why, floor) || titled(&terms, f) || named(&terms, f) }
    });
    let leaders: HashSet<String> = found
        .iter()
        .filter(|f| f.why.via.is_none())
        .map(|f| f.hit.title.clone())
        .collect();
    found.retain(|f| f.why.via.as_ref().is_none_or(|v| leaders.contains(v)));
    found
}

fn tells(why: &Why, floor: f64) -> bool {
    why.cosine.is_none_or(|c| c >= floor) || why.matched >= ENOUGH_WORDS
}

/// The message has a word of the note's title: a title is what the note is about, so its words
/// are never in passing (「麻糬」, "Nina" alone say little to the model).
fn titled(terms: &HashSet<String>, f: &Found) -> bool {
    text::terms(&f.hit.title).iter().any(|t| terms.contains(t))
}

/// The message says a name that the chunk writes as one: capitals after the first letter, or
/// letters with digits. The model does not know such words, and nobody says them by the way.
fn named(terms: &HashSet<String>, f: &Found) -> bool {
    let c = &f.hit.chunk;
    [&f.hit.title, &c.heading, &c.body]
        .iter()
        .flat_map(|t| t.split(|c: char| !c.is_ascii_alphanumeric()))
        .filter(|w| w.len() >= NAME_CHARS && is_name(w))
        .any(|w| terms.contains(&w.to_lowercase()))
}

fn is_name(word: &str) -> bool {
    let has = |f: fn(&char) -> bool| word.chars().any(|c| f(&c));
    word.chars().skip(1).any(|c| c.is_ascii_uppercase())
        || (has(char::is_ascii_digit) && has(char::is_ascii_alphabetic))
}

#[cfg(test)]
#[path = "relevant_tests.rs"]
mod tests;
