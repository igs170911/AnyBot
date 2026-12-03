//! Cutting a note into chunks by heading (each at most about 500 characters), finding its `[[links]]`, marking a chunk stale (FR-mem-2, 5, 6).

use crate::words::STALE_MARK;

/// Longest chunk, in characters.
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

/// Cut a section that is too long at paragraph breaks (or sentence ends), or inside a long paragraph.
fn cut(body: &str, start: usize, end: usize, out: &mut Vec<(usize, usize)>) {
    let mut from = start;
    let mut candidate: Option<usize> = None;
    let mut count = 0usize;
    for (i, c) in body[start..end].char_indices() {
        let at = start + i;
        if count >= MAX_CHARS {
            let to = candidate.filter(|b| *b > from).unwrap_or(at);
            out.push(trimmed(body, from, to));
            from = to;
            candidate = None;
            count = body[from..at].chars().count();
        }
        count += 1;
        let sentence_end = matches!(c, '。' | '！' | '？') && count > MAX_CHARS / 2;
        if body[at..].starts_with("\n\n") || sentence_end {
            candidate = Some(at + c.len_utf8());
        }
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
    use super::*;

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
