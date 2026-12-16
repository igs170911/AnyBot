//! Figure blocks (widget, chart, mermaid, markmap) of old answers, shrunk to one line for the model.

use serde_json::Value;

/// Blocks shorter than this stay (a line would save next to nothing).
const MIN_CHARS: usize = 300;
const KINDS: [&str; 4] = ["widget", "chart", "mermaid", "markmap"];

/// How many backticks open a fence on this line, and what follows them.
fn fence_of(line: &str) -> Option<(usize, &str)> {
    let t = line.trim_start_matches(' ');
    if line.len() - t.len() > 3 {
        return None;
    }
    let n = t.chars().take_while(|c| *c == '`').count();
    (n >= 3).then(|| (n, t[n..].trim()))
}

/// Whether `line` closes a fence opened with `n` backticks.
fn closes(line: &str, n: usize) -> bool {
    fence_of(line).is_some_and(|(m, rest)| m >= n && rest.is_empty())
}

/// Every closed figure block of 300 characters or more becomes one line; the rest is untouched.
pub(crate) fn shrink(text: &str, seq: u64) -> String {
    if !KINDS.iter().any(|k| text.contains(k)) {
        return text.to_owned();
    }
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let Some((n, info)) = fence_of(line.trim_end_matches(['\n', '\r'])) else {
            out.push_str(line);
            i += 1;
            continue;
        };
        let end = lines[i + 1..]
            .iter()
            .position(|l| closes(l.trim_end_matches(['\n', '\r']), n))
            .map(|p| i + 1 + p);
        let Some(end) = end else {
            // not closed: what follows is not ours to touch
            out.extend(lines[i..].iter().copied());
            break;
        };
        out.push_str(&block_or_line(&lines[i..=end], info, seq));
        i = end + 1;
    }
    out
}

/// The block of these lines (fence to fence), or the one line that stands for it.
fn block_or_line(block: &[&str], info: &str, seq: u64) -> String {
    let all: String = block.concat();
    let kind = info
        .split(|c: char| c.is_whitespace() || c == ':')
        .next()
        .unwrap_or("");
    let chars = all.trim_end_matches(['\n', '\r']).chars().count();
    if !KINDS.contains(&kind) || chars < MIN_CHARS {
        return all;
    }
    let body: String = block[1..block.len() - 1].concat();
    let mut line = crate::words::figure_gone(kind, &title_of(kind, &body), chars, seq);
    if all.ends_with('\n') {
        line.push('\n');
    }
    line
}

fn clip(s: &str) -> String {
    s.trim().chars().take(40).collect()
}

/// A short name for the figure, empty when there is none to be found.
fn title_of(kind: &str, body: &str) -> String {
    match kind {
        "widget" => attr_title(body),
        "chart" => json_title(body).unwrap_or_else(|| attr_title(body)),
        "mermaid" => body
            .lines()
            .find_map(|l| l.trim().strip_prefix("title "))
            .map(clip)
            .unwrap_or_default(),
        _ => body
            .lines()
            .find_map(|l| l.trim_start().strip_prefix('#'))
            .map(|t| clip(t.trim_start_matches('#')))
            .unwrap_or_default(),
    }
}

/// The first `title="…"` of an HTML-like body.
fn attr_title(body: &str) -> String {
    let key = "title=\"";
    let Some(at) = body.find(key) else {
        return String::new();
    };
    let rest = &body[at + key.len()..];
    rest.find('"')
        .map(|end| clip(&rest[..end]))
        .unwrap_or_default()
}

/// The `title` field of a JSON body.
fn json_title(body: &str) -> Option<String> {
    let v: Value = serde_json::from_str(body).ok()?;
    Some(clip(v.get("title")?.as_str()?))
}
