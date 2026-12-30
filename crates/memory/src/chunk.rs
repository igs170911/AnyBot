//! Cutting a note into chunks by heading (each at most about 500 characters), finding its `[[links]]`, marking a chunk stale (FR-mem-2, 5, 6).

use std::ops::Range;

use anybot_core::links::whole_spans;

use crate::words::STALE_MARK;

/// Longest chunk, in characters; only a link longer than this makes a longer one.
pub const MAX_CHARS: usize = 500;

/// A chunk cut from a note: `body` is a piece of the note's own text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// The nearest heading (the note's title before the first one).
    pub heading: String,
    /// The text, exactly as in the note.
    pub body: String,
    /// Marked as no longer true.
    pub stale: bool,
}

fn heading_of(line: &str) -> Option<String> {
    let t = line.trim_start();
    let hashes = t.chars().take_while(|c| *c == '#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let rest = &t[hashes..];
    rest.starts_with(' ')
        .then(|| rest.trim().trim_end_matches('#').trim().to_owned())
}

/// `(heading, start, end)` of each section of `body`, in bytes.
fn sections(title: &str, body: &str) -> Vec<(String, usize, usize)> {
    let mut out: Vec<(String, usize, usize)> = Vec::new();
    let mut heading = title.to_owned();
    let mut start = 0;
    let mut fence = false;
    let mut at = 0;
    for line in body.split_inclusive('\n') {
        if line.trim_start().starts_with("```") {
            fence = !fence;
        }
        if !fence && let Some(h) = heading_of(line) {
            out.push((heading, start, at));
            heading = h;
            start = at;
        }
        at += line.len();
    }
    out.push((heading, start, body.len()));
    out
}

/// The span of `body[start..end]` without the white space around it.
fn trimmed(body: &str, start: usize, end: usize) -> (usize, usize) {
    let s = &body[start..end];
    let lead = s.len() - s.trim_start().len();
    (start + lead, start + lead + s.trim().len())
}

/// Where to cut `body[from..limit]`, which is as long as a chunk may be: after the last paragraph (or a sentence of its
/// second half), else after the last line of its second half, else at `limit`; never inside one of `kept`
/// (INV-mem-10), so a link that begins just before `limit` goes to the next chunk whole.
fn break_at(body: &str, from: usize, limit: usize, kept: &[Range<usize>]) -> usize {
    let inside = |at: usize| kept.iter().find(|r| r.start < at && at < r.end);
    let (mut good, mut line) = (None, None);
    for (n, (i, c)) in body[from..limit].char_indices().enumerate() {
        let (at, after) = (from + i, from + i + c.len_utf8());
        let late = n >= MAX_CHARS / 2;
        let sentence_end = late && matches!(c, '。' | '！' | '？');
        if after == from || inside(after).is_some() {
            continue;
        }
        if body[at..].starts_with("\n\n") || sentence_end {
            good = Some(after);
        }
        if late && c == '\n' {
            line = Some(after);
        }
    }
    good.or(line).unwrap_or_else(|| match inside(limit) {
        Some(r) if r.start > from => r.start,
        Some(r) => r.end,
        None => limit,
    })
}

/// Cut a section that is too long into chunks (see [`break_at`]).
fn cut(body: &str, start: usize, end: usize, out: &mut Vec<(usize, usize)>) {
    let kept: Vec<Range<usize>> = whole_spans(&body[start..end])
        .into_iter()
        .map(|r| start + r.start..start + r.end)
        .collect();
    let mut from = start;
    while let Some((i, _)) = body[from..end].char_indices().nth(MAX_CHARS) {
        let to = break_at(body, from, from + i, &kept);
        out.push(trimmed(body, from, to));
        from = to;
    }
    out.push(trimmed(body, from, end));
}

/// Whether the chunk is marked 「（以前）」 after its heading line.
pub fn is_stale(text: &str) -> bool {
    let t = text.trim_start();
    let t = if t.starts_with('#') {
        t.split_once('\n').map_or("", |(_, rest)| rest)
    } else {
        t
    };
    t.trim_start().starts_with(STALE_MARK)
}

/// The chunk with 「（以前）」 put after its heading line (or in front).
pub fn mark_stale(text: &str) -> String {
    if is_stale(text) {
        return text.to_owned();
    }
    match text.split_once('\n') {
        Some((first, rest)) if first.trim_start().starts_with('#') => {
            format!("{first}\n{STALE_MARK}{}", rest.trim_start())
        }
        _ => format!("{STALE_MARK}{text}"),
    }
}

/// Cut points that keep a 「（以前）」 paragraph in a chunk of its own.
fn groups(body: &str, s: usize, e: usize) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize, bool)> = Vec::new();
    let mut from = s;
    let text = &body[s..e];
    let mut ends: Vec<usize> = text.match_indices("\n\n").map(|(i, _)| s + i).collect();
    ends.push(e);
    for end in ends {
        let (ps, pe) = trimmed(body, from, end);
        from = end;
        if ps >= pe {
            continue;
        }
        let stale = is_stale(&body[ps..pe]);
        match out.last_mut() {
            Some(last) if last.2 == stale => last.1 = pe,
            _ => out.push((ps, pe, stale)),
        }
    }
    out.into_iter().map(|(a, b, _)| (a, b)).collect()
}

/// `new` as the live text and `old` kept after it, marked 「（以前）」: what the section
/// says now and what it said before (FR-mem-5).
pub fn supersede(old: &str, new: &str) -> String {
    match old.split_once('\n') {
        Some((first, rest)) if first.trim_start().starts_with('#') => {
            format!(
                "{first}\n{}\n\n{STALE_MARK}{}",
                new.trim(),
                rest.trim_start()
            )
        }
        _ => format!("{}\n\n{STALE_MARK}{}", new.trim(), old.trim_start()),
    }
}

/// The chunks of a note, in order.
pub fn split(title: &str, body: &str) -> Vec<Piece> {
    let mut spans = Vec::new();
    let mut heads = Vec::new();
    for (heading, start, end) in sections(title, body) {
        let (s, e) = trimmed(body, start, end);
        if s >= e {
            continue;
        }
        let before = spans.len();
        for (gs, ge) in groups(body, s, e) {
            if body[gs..ge].chars().count() <= MAX_CHARS {
                spans.push((gs, ge));
            } else {
                cut(body, gs, ge, &mut spans);
            }
        }
        heads.extend(std::iter::repeat_n(heading, spans.len() - before));
    }
    spans
        .into_iter()
        .zip(heads)
        .filter(|((s, e), _)| s < e)
        .map(|((s, e), heading)| Piece {
            stale: is_stale(&body[s..e]),
            heading,
            body: body[s..e].to_owned(),
        })
        .collect()
}

/// The titles `[[…]]` links in `body` point at, once each, in order.
pub fn links(body: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = body;
    while let Some(open) = rest.find("[[") {
        let after = &rest[open + 2..];
        let Some(close) = after.find("]]") else { break };
        let inner = &after[..close];
        rest = &after[close + 2..];
        let title = inner.split('|').next().unwrap_or("").trim();
        if title.is_empty() || title.chars().count() > 80 || title.contains('\n') {
            continue;
        }
        if !out.iter().any(|t| t.to_lowercase() == title.to_lowercase()) {
            out.push(title.to_owned());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    /// A list of products with their links, long enough for several chunks.
    fn products(codes: &[String], pad: usize) -> String {
        let mut out = format!("## 連結\n{}\n", "字".repeat(pad));
        for (i, c) in codes.iter().enumerate() {
            out.push_str(&format!("- 產品{i}：https://s.shopee.tw/{c}\n"));
        }
        out
    }

    proptest! {
        // INV-mem-10: the note of 12-26 lost half of a link to the next chunk, and the half was posted
        #[test]
        fn every_link_of_a_note_is_whole_in_a_chunk(
            codes in proptest::collection::vec("[A-Za-z0-9]{8,12}", 1..60), pad in 0usize..60, lines in any::<bool>(),
        ) {
            let mut body = products(&codes, pad);
            if !lines {
                body = body.replace("\n- ", " ");
            }
            let chunks = split("t", &body);
            for c in &codes {
                let link = format!("https://s.shopee.tw/{c}");
                prop_assert!(chunks.iter().any(|p| p.body.contains(&link)), "{link} is cut");
            }
            let told: Vec<&str> = chunks.iter().flat_map(|p| anybot_core::links::links(&p.body)).collect();
            prop_assert_eq!(told, anybot_core::links::links(&body), "a chunk tells a link the note does not have");
        }

        #[test]
        fn nothing_of_a_note_is_lost_and_no_chunk_is_too_long(body in "[字a 。\n]{0,1800}") {
            let chunks = split("t", &body);
            let plain = |t: &str| t.split_whitespace().collect::<String>();
            let all: String = chunks.iter().map(|p| plain(&p.body)).collect();
            prop_assert_eq!(all, plain(&body));
            prop_assert!(chunks.iter().all(|p| p.body.chars().count() <= MAX_CHARS));
        }
    }

    #[test]
    fn a_link_longer_than_a_chunk_stays_whole() {
        let link = format!("https://a.tw/{}", "x".repeat(700));
        let p = split("t", &format!("{}{link} 之後", "字".repeat(490)));
        assert_eq!(p.len(), 3);
        assert_eq!(p[1].body, link);
        assert_eq!(p[2].body, "之後");
    }

    #[test]
    fn a_note_is_cut_at_headings_and_the_first_chunk_is_named_by_the_title() {
        let p = split("王小明", "負責合約\n\n## 電話\n0988\n\n## 住址\n台北");
        let heads: Vec<_> = p.iter().map(|c| c.heading.as_str()).collect();
        assert_eq!(heads, ["王小明", "電話", "住址"]);
        assert_eq!(p[1].body, "## 電話\n0988");
    }

    #[test]
    fn a_long_section_is_cut_into_pieces_of_at_most_500_characters() {
        // FR-mem-2
        let para = "字".repeat(300);
        let body = format!("{para}\n\n{para}\n\n{para}");
        let p = split("t", &body);
        assert_eq!(p.len(), 3, "cut at the paragraph breaks");
        let solid = "字".repeat(1200);
        let p = split("t", &solid);
        assert_eq!(p.len(), 3);
        assert!(p.iter().all(|c| c.body.chars().count() <= MAX_CHARS));
        assert_eq!(p.iter().map(|c| c.body.as_str()).collect::<String>(), solid);
    }

    #[test]
    fn headings_inside_code_fences_do_not_cut_and_empty_notes_have_no_chunks() {
        let p = split("t", "a\n```\n# not a heading\n```\nb");
        assert_eq!(p.len(), 1);
        assert!(split("t", "  \n\n").is_empty());
    }

    #[test]
    fn stale_is_a_mark_after_the_heading() {
        // FR-mem-5
        assert!(!is_stale("## 電話\n0988"));
        let marked = mark_stale("## 電話\n0988");
        assert_eq!(marked, "## 電話\n（以前）0988");
        assert!(is_stale(&marked));
        assert!(is_stale(&mark_stale("0988")));
        assert_eq!(mark_stale(&marked), marked);
        assert!(split("t", &marked)[0].stale);
    }

    #[test]
    fn what_was_true_before_is_a_chunk_of_its_own() {
        let old = "## 電話\n0988-111-222";
        let body = supersede(old, "0912-333-444");
        assert_eq!(body, "## 電話\n0912-333-444\n\n（以前）0988-111-222");
        let p = split("王小明", &body);
        assert_eq!(p.len(), 2);
        assert!(!p[0].stale && p[1].stale);
        assert_eq!(p[1].heading, "電話");
        let plain = supersede("電話 0988", "電話 0912");
        assert_eq!(split("t", &plain).len(), 2);
    }

    #[test]
    fn links_are_found_once_and_aliases_are_cut_off() {
        // FR-mem-6
        let l = links("在 [[A 公司]] 工作，見 [[a 公司|公司]]、[[ ]] 和 [[王小明]]");
        assert_eq!(l, ["A 公司", "王小明"]);
        assert!(links("[[沒有結尾").is_empty());
    }
}
