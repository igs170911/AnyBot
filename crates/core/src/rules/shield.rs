//! Which parts of a text a rule may change (FR-rule-6): code blocks, inline code,
//! web addresses, file paths and the words a rule is told to leave alone stay as they are.

/// A piece of a text and whether it is shielded from changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seg {
    /// The text of the piece.
    pub text: String,
    /// Shielded pieces are never changed.
    pub shielded: bool,
}

fn seg(text: &str, shielded: bool) -> Seg {
    Seg {
        text: text.to_owned(),
        shielded,
    }
}

fn is_fence(line: &str) -> bool {
    line.trim_start().starts_with("```")
}

/// The text cut into fenced code (every line of it, fences included) and the rest.
fn fences(text: &str) -> Vec<Seg> {
    let mut out: Vec<Seg> = Vec::new();
    let mut inside = false;
    for line in text.split_inclusive('\n') {
        let fence = is_fence(line);
        let shielded = inside || fence;
        if fence {
            inside = !inside;
        }
        match out.last_mut() {
            Some(last) if last.shielded == shielded => last.text.push_str(line),
            _ => out.push(seg(line, shielded)),
        }
    }
    out
}

/// Inline code between backticks stays; an unclosed backtick shields the rest of the line.
fn inline_code(text: &str) -> Vec<Seg> {
    let mut out = Vec::new();
    let mut plain = String::new();
    let mut rest = text;
    while let Some(i) = rest.find('`') {
        plain.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let end = after
            .find('`')
            .map_or_else(|| after.find('\n').unwrap_or(after.len()), |j| j + 1);
        if !plain.is_empty() {
            out.push(seg(&std::mem::take(&mut plain), false));
        }
        let take = (i + 1 + end).min(rest.len());
        out.push(seg(&rest[i..take], true));
        rest = &rest[take..];
    }
    plain.push_str(rest);
    if !plain.is_empty() {
        out.push(seg(&plain, false));
    }
    out
}

fn stops(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '，' | '。'
                | '、'
                | '；'
                | '：'
                | '！'
                | '？'
                | '）'
                | '」'
                | '』'
                | '”'
                | '’'
                | '》'
                | '】'
        )
}

fn starts_path(rest: &str, prev: Option<char>) -> bool {
    let before_ok = prev.is_none_or(|p| p.is_whitespace() || !p.is_ascii_alphanumeric());
    let mut it = rest.chars();
    let (a, b) = (it.next(), it.next());
    let head = match (a, b) {
        (Some('~' | '.'), Some('/')) => true,
        (Some('/'), Some(n)) => n.is_ascii_alphanumeric() || matches!(n, '.' | '_' | '~'),
        _ => false,
    };
    before_ok && head
}

/// Web addresses and file paths in a piece of plain text.
fn addresses(text: &str) -> Vec<Seg> {
    let mut out = Vec::new();
    let mut plain = String::new();
    let mut iter = text.char_indices().peekable();
    let mut prev: Option<char> = None;
    while let Some((i, c)) = iter.next() {
        let rest = &text[i..];
        let web = rest.starts_with("http://") || rest.starts_with("https://");
        if web || starts_path(rest, prev) {
            let len = rest.find(stops).unwrap_or(rest.len());
            if !plain.is_empty() {
                out.push(seg(&std::mem::take(&mut plain), false));
            }
            out.push(seg(&rest[..len], true));
            let end = i + len;
            while iter.peek().is_some_and(|(j, _)| *j < end) {
                iter.next();
            }
            prev = rest[..len].chars().last();
            continue;
        }
        plain.push(c);
        prev = Some(c);
    }
    if !plain.is_empty() {
        out.push(seg(&plain, false));
    }
    out
}

/// Pieces of `text` that a rule may not change: split so that shielded and open pieces alternate
/// and put together they are the text. `keep` are words that must stay as they are.
pub fn shield(text: &str, keep: &[String]) -> Vec<Seg> {
    let mut out = Vec::new();
    for f in fences(text) {
        if f.shielded {
            out.push(f);
            continue;
        }
        for c in inline_code(&f.text) {
            if c.shielded {
                out.push(c);
                continue;
            }
            for a in addresses(&c.text) {
                if a.shielded {
                    out.push(a);
                } else {
                    out.extend(words(&a.text, keep));
                }
            }
        }
    }
    out
}

/// `keep` words found in an open piece become shielded pieces.
fn words(text: &str, keep: &[String]) -> Vec<Seg> {
    let mut out = vec![seg(text, false)];
    for w in keep.iter().filter(|w| !w.is_empty()) {
        let mut next = Vec::new();
        for s in out {
            if s.shielded {
                next.push(s);
                continue;
            }
            let mut rest = s.text.as_str();
            while let Some(i) = rest.find(w.as_str()) {
                if i > 0 {
                    next.push(seg(&rest[..i], false));
                }
                next.push(seg(w, true));
                rest = &rest[i + w.len()..];
            }
            if !rest.is_empty() {
                next.push(seg(rest, false));
            }
        }
        out = next;
    }
    out
}

/// The text with `f` applied to every piece that is not shielded.
pub fn map_open(text: &str, keep: &[String], f: impl Fn(&str) -> String) -> String {
    shield(text, keep)
        .into_iter()
        .map(|s| if s.shielded { s.text } else { f(&s.text) })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(text: &str) -> String {
        map_open(text, &[], str::to_uppercase)
    }

    #[test]
    fn code_addresses_and_paths_are_left_alone() {
        assert_eq!(open("a `b` c"), "A `b` C");
        assert_eq!(
            open("x\n```\nfn a() {}\n```\ny"),
            "X\n```\nfn a() {}\n```\nY"
        );
        assert_eq!(open("see https://ex.com/a end"), "SEE https://ex.com/a END");
        assert_eq!(open("in /home/me/f.txt ok"), "IN /home/me/f.txt OK");
        assert_eq!(open("in ~/f.txt ok"), "IN ~/f.txt OK");
        assert_eq!(
            open("and/or"),
            "AND/OR",
            "a slash inside a word is not a path"
        );
        assert_eq!(
            open("`open"),
            "`open",
            "an unclosed backtick shields the rest of its line"
        );
    }

    #[test]
    fn named_words_stay() {
        let keep = vec!["Foo".to_owned()];
        assert_eq!(map_open("a Foo b", &keep, str::to_uppercase), "A Foo B");
    }

    #[test]
    fn the_pieces_put_together_are_the_text() {
        let t = "a `b` /x/y https://q.r\n```\nz\n```\nw";
        let joined: String = shield(t, &[]).into_iter().map(|s| s.text).collect();
        assert_eq!(joined, t);
    }
}
