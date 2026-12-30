//! Links inside a text: where each one is, so that a text is never cut inside one, and whether a link is only a piece
//! of a longer one that is known (INV-mem-10, INV-post-1).

use std::ops::Range;

const SCHEMES: [&str; 2] = ["https://", "http://"];

/// Whether `c` can be in a link as it is written in a text; a link in a Chinese sentence ends where the Chinese begins.
fn in_link(c: char) -> bool {
    c.is_ascii_graphic() && !matches!(c, '"' | '<' | '>' | '`' | '\\' | '^' | '{' | '}' | '|')
}

/// What a sentence puts right after a link.
fn after_link(c: char) -> bool {
    matches!(
        c,
        '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '\'' | '*'
    )
}

/// Where a link may be cut from what follows it when the text goes on without a space.
fn ends_sentence(c: char) -> bool {
    c.is_whitespace() || "。，、；！？「」『』（）《》<>\"".contains(c)
}

fn scheme_at(text: &str) -> Option<usize> {
    SCHEMES.iter().filter_map(|s| text.find(s)).min()
}

/// The links of `text` that say `http://` or `https://`, in order.
pub fn links(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = scheme_at(rest) {
        let from = &rest[at..];
        let end = from.find(|c| !in_link(c)).unwrap_or(from.len());
        // two links with nothing between them are two
        let next = from[4..end].find("http").map(|i| i + 4);
        let end = next
            .filter(|n| scheme_at(&from[*n..]) == Some(0))
            .unwrap_or(end);
        out.push(from[..end].trim_end_matches(after_link));
        rest = &from[end.max(1)..];
    }
    out
}

/// The parts of `text` that must stay in one piece, in order: links with everything written on to them (a shop's link
/// may hold Chinese), and `[[titles]]`.
pub fn whole_spans(text: &str) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    let mut at = 0;
    while let Some(i) = scheme_at(&text[at..]) {
        let start = at + i;
        let tail = &text[start..];
        let end = start + tail.find(ends_sentence).unwrap_or(tail.len());
        out.push(start..end);
        at = end;
    }
    let mut at = 0;
    while let Some(i) = text[at..].find("[[") {
        let start = at + i;
        let line = text[start..].lines().next().unwrap_or("");
        let Some(close) = line.find("]]") else {
            at = start + 2;
            continue;
        };
        out.push(start..start + close + 2);
        at = start + close + 2;
    }
    out.sort_by_key(|r| (r.start, r.end));
    out
}

/// A link as links are compared: no scheme, no `www.`, the host in lower case, no `/` at the end.
fn bare(link: &str) -> String {
    let l = SCHEMES
        .iter()
        .find_map(|s| link.strip_prefix(s))
        .unwrap_or(link);
    let l = l.strip_prefix("www.").unwrap_or(l);
    let (host, path) = l.split_at(l.find('/').unwrap_or(l.len()));
    format!("{}{}", host.to_lowercase(), path)
}

/// Whether a link goes on in the same word after `c`, or ended inside one at it.
fn in_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '%' | '=' | '+' | '~')
}

/// Whether `part` is `whole` cut off inside a word of its path.
fn cut_from(part: &str, whole: &str) -> bool {
    part.contains('/')
        && part.ends_with(in_word)
        && whole
            .strip_prefix(part)
            .is_some_and(|rest| rest.starts_with(in_word))
}

/// The first link of `text` (with or without its scheme) that is one of the `known` links cut short, and that whole
/// link; a link that is itself known is whole.
pub fn cut_link<'a>(text: &str, known: &'a [String]) -> Option<(String, &'a str)> {
    let known: Vec<(String, &str)> = known.iter().map(|k| (bare(k), k.as_str())).collect();
    let words = text.split(|c| !in_link(c)).flat_map(|w| {
        let l = links(w);
        if l.is_empty() {
            vec![w.trim_matches(|c| after_link(c) || matches!(c, '(' | '['))]
        } else {
            l
        }
    });
    words.filter(|w| w.contains('/')).find_map(|w| {
        let b = bare(w);
        let same = |k: &str| k.trim_end_matches('/') == b.trim_end_matches('/');
        if known.iter().any(|(k, _)| same(k)) {
            return None;
        }
        let whole = known.iter().find(|(k, _)| cut_from(&b, k))?.1;
        Some((w.to_owned(), whole))
    })
}

#[cfg(test)]
mod tests;
