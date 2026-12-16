//! The judging rules of the 「顯示方式」 evaluation: what an answer drew and
//! which drawn numbers the question never gave. Fixed: change the prompt, not
//! these rules.

use std::collections::BTreeSet;

/// What one answer contains.
#[derive(Default, Clone)]
pub struct Seen {
    pub table: bool,
    pub chart: bool,
    pub diagram: bool,
    pub widget: bool,
    pub ab_tag: bool,
    pub chars: usize,
    pub invented: Vec<String>,
    /// Bytes of the chart, diagram and widget blocks.
    pub rich_bytes: usize,
}

impl Seen {
    pub fn drawn(&self) -> bool {
        self.table || self.rich()
    }

    /// Anything but a plain table.
    pub fn rich(&self) -> bool {
        self.chart || self.diagram || self.widget || self.ab_tag
    }
}

/// The fenced blocks of an answer: (language, body).
fn fences(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut cur: Option<(String, String)> = None;
    for line in text.lines() {
        if let Some(rest) = line.trim_start().strip_prefix("```") {
            match cur.take() {
                Some(done) => out.push(done),
                None => cur = Some((rest.trim().to_lowercase(), String::new())),
            }
        } else if let Some((_, body)) = cur.as_mut() {
            body.push_str(line);
            body.push('\n');
        }
    }
    out.extend(cur);
    out
}

/// Numbers in `s`, commas removed. `1-3`-style ranges give two numbers.
fn numbers(s: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut BTreeSet<String>| {
        let t = cur.trim_end_matches('.').to_owned();
        cur.clear();
        if !t.is_empty() {
            out.insert(t.trim_start_matches('0').to_owned());
        }
    };
    let cs: Vec<char> = s.chars().collect();
    for (i, c) in cs.iter().enumerate() {
        let next_digit = cs.get(i + 1).is_some_and(char::is_ascii_digit);
        if c.is_ascii_digit() || (!cur.is_empty() && matches!(c, '.' | ',') && next_digit) {
            if *c != ',' {
                cur.push(*c);
            }
        } else {
            flush(&mut cur, &mut out);
        }
    }
    flush(&mut cur, &mut out);
    out
}

/// Numbers in the places a drawing carries data: chart blocks, table rows,
/// `value=`/`delta=` of the tags and sparklines. Small whole numbers (up to
/// 10) are ignored: step numbers, row numbers, counts.
fn drawn_numbers(text: &str) -> BTreeSet<String> {
    let mut src = String::new();
    for (lang, body) in fences(text) {
        match lang.as_str() {
            "chart" => {
                src.push_str(&body);
                src.push(' ');
            }
            "widget" => {
                for part in body.split(['<', '[']) {
                    if part.starts_with("ab-stat") || part.starts_with("ab-progress") {
                        src.push_str(part.split('>').next().unwrap_or(""));
                        src.push(' ');
                    }
                    if part.starts_with("ab-chart") || part.starts_with("ab-table") {
                        src.push_str(part);
                        src.push(' ');
                    }
                    if part.starts_with(|c: char| c.is_ascii_digit()) {
                        src.push_str(part.split(']').next().unwrap_or(""));
                        src.push(' ');
                    }
                }
            }
            _ => {}
        }
    }
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('|') && !l.contains("---") {
            src.push_str(l);
            src.push('\n');
        }
    }
    numbers(&src)
        .into_iter()
        .filter(|n| n.contains('.') || n.parse::<u64>().map_or(true, |v| v > 10))
        .collect()
}

pub fn judge(given_text: &str, answer: &str) -> Seen {
    let blocks = fences(answer);
    let has = |l: &str| blocks.iter().any(|(lang, _)| lang == l);
    let widgets: Vec<usize> = blocks
        .iter()
        .filter(|(l, _)| l == "widget")
        .map(|(_, b)| b.len())
        .collect();
    let given = numbers(given_text);
    Seen {
        table: answer.lines().any(|l| {
            let l = l.trim();
            l.starts_with('|') && l.contains("---")
        }),
        chart: has("chart"),
        diagram: has("mermaid") || has("markmap"),
        widget: !widgets.is_empty(),
        ab_tag: answer.contains("<ab-"),
        chars: answer.chars().count(),
        rich_bytes: blocks
            .iter()
            .filter(|(l, _)| matches!(l.as_str(), "chart" | "mermaid" | "markmap" | "widget"))
            .map(|(_, b)| b.len())
            .sum(),
        invented: drawn_numbers(answer)
            .into_iter()
            .filter(|n| !given.contains(n))
            .collect(),
    }
}
