//! `read`: the page's text, its tables, a search in it, and the elements a
//! tool can act on, each with a number that stays the same on later reads of
//! the same page (FR-br-5, NFR-br-6).

use anybot_tools::MAX_RESULT_CHARS;
use serde_json::{Value, json};

use crate::error::Result;
use crate::page::Page;
use crate::words;

/// Most characters of page text handed over (FR-br-5).
pub const MAX_TEXT: usize = 20_000;
/// Room kept for the elements beside a long text, in characters.
const ELEMENTS_ROOM: usize = 8_000;
/// Room kept for what is said around them (how to read on, whose browser it is).
const NOTES: usize = 400;
/// Most rows of a table handed over at once.
const MAX_ROWS: u64 = 60;
/// Most elements listed (FR-br-5).
pub const MAX_ELEMENTS: usize = 250;

pub(crate) const SCRIPT: &str = include_str!("js/read.js");

/// What a read shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Text and the element list (the default).
    Text,
    /// Only the element list.
    Elements,
    /// The tables of the page.
    Table,
    /// Lines and elements containing a word.
    Find,
}

impl Mode {
    /// The mode named in the arguments; anything unknown is the default.
    pub fn parse(s: Option<&str>) -> Self {
        match s {
            Some("elements") => Self::Elements,
            Some("table") => Self::Table,
            Some("find") => Self::Find,
            _ => Self::Text,
        }
    }
}

/// Walk the page and return what the script found (and number its elements).
pub async fn scan(page: &Page, query: Option<&str>, from: u64) -> Result<Value> {
    page.script(SCRIPT, &scan_opts(query, from)).await
}

/// The options the scan script takes.
pub(crate) fn scan_opts(query: Option<&str>, from: u64) -> Value {
    json!({ "maxText": MAX_TEXT, "maxEls": MAX_ELEMENTS, "query": query, "from": from })
}

fn element_line(e: &Value) -> String {
    let s = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("");
    let flag = |k: &str| e.get(k).and_then(Value::as_bool);
    let id = e.get("id").and_then(Value::as_u64).unwrap_or(0);
    let kind = if s("kind").is_empty() {
        s("tag").to_owned()
    } else {
        format!("{} {}", s("tag"), s("kind"))
    };
    let mut line = format!("[{id}] {kind}「{}」", s("label"));
    if flag("masked") == Some(true) {
        line.push_str(words::FILLED);
    } else if !s("value").is_empty() {
        line.push_str(&words::value_is(s("value")));
    }
    if let Some(on) = flag("checked") {
        line.push_str(if on { words::CHECKED } else { words::UNCHECKED });
    }
    if let Some(opts) = e.get("options").and_then(Value::as_array) {
        let names: Vec<&str> = opts.iter().filter_map(Value::as_str).collect();
        line.push_str(&words::options_are(&names.join(" | ")));
    }
    if !s("href").is_empty() {
        line.push_str(&format!(" → {}", s("href")));
    }
    if flag("disabled") == Some(true) {
        line.push_str(words::DISABLED);
    }
    line
}

/// The elements that fit in `room` characters, the ones in sight first (`near`), in the order of the page.
fn elements_block(v: &Value, room: usize) -> String {
    let all = v.get("elements").and_then(Value::as_array);
    let mut lines: Vec<(u64, usize, String)> = all
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, e)| {
            let near = e.get("near").and_then(Value::as_u64);
            (near.unwrap_or(i as u64), i, element_line(e))
        })
        .collect();
    let found = lines.len();
    lines.sort_by_key(|(near, ..)| *near);
    let mut left = room;
    let fit = lines
        .iter()
        .take_while(|(.., line)| {
            let long = line.chars().count() + 1;
            let fits = long <= left;
            left = left.saturating_sub(long);
            fits
        })
        .count();
    lines.truncate(fit);
    lines.sort_by_key(|(_, i, _)| *i);
    let list: Vec<String> = lines.into_iter().map(|(.., line)| line).collect();
    let unseen = v.get("more").and_then(Value::as_u64).unwrap_or(0);
    let more = unseen + (found - fit) as u64;
    let mut out = if list.is_empty() {
        words::NO_ELEMENTS.to_owned()
    } else {
        format!("{}\n{}", words::ELEMENTS_HEAD, list.join("\n"))
    };
    if more > 0 {
        out.push('\n');
        out.push_str(&words::more_elements(more));
    }
    out
}

/// The first `rows` rows of each table.
fn table_lines(tables: &[Value], rows: usize) -> String {
    let mut out = Vec::new();
    for (i, t) in tables.iter().enumerate() {
        out.push(words::table_head(i + 1));
        for row in t.as_array().into_iter().flatten().take(rows) {
            let cells: Vec<&str> = row
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            out.push(cells.join(" | "));
        }
    }
    out.join("\n")
}

fn tables_block(v: &Value, from: u64, room: usize) -> String {
    let tables = v.get("tables").and_then(Value::as_array);
    let Some(tables) = tables.filter(|t| !t.is_empty()) else {
        return words::NO_TABLES.to_owned();
    };
    let mut shown = MAX_ROWS;
    let mut out = table_lines(tables, MAX_ROWS as usize);
    while shown > 1 && out.chars().count() > room {
        shown /= 2;
        out = table_lines(tables, shown as usize);
    }
    let rows = v.get("rows").and_then(Value::as_u64).unwrap_or(0);
    let next = from + shown;
    if next < rows {
        out.push('\n');
        out.push_str(&words::rows_cut(next, rows));
    }
    out
}

/// The page's text in `room` characters, and where it goes on.
fn text_block(v: &Value, room: usize) -> String {
    let text = v.get("text").and_then(Value::as_str).unwrap_or("");
    let n = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
    let end = text
        .char_indices()
        .nth(room)
        .map_or(text.len(), |(at, _)| at);
    let (shown, rest) = text.split_at(end);
    // the page counts as JavaScript does
    let next = n("next").saturating_sub(rest.encode_utf16().count() as u64);
    if rest.is_empty() && v.get("cut").and_then(Value::as_bool) != Some(true) {
        return shown.to_owned();
    }
    format!("{shown}\n{}", words::text_goes_on(next, n("total")))
}

/// What the model reads for a scan result in `mode`, read from `from` on: never longer than a tool's result may be, so
/// neither the elements nor the word on how to read on is cut off (INV-br-6).
pub fn render(v: &Value, mode: Mode, from: u64) -> String {
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("");
    let head = words::page_head(s("url"), s("title"));
    let room = MAX_RESULT_CHARS.saturating_sub(head.chars().count() + NOTES);
    let body = match mode {
        Mode::Elements => elements_block(v, room),
        Mode::Table => tables_block(v, from, room),
        Mode::Find => {
            let lines: Vec<&str> = v
                .get("found")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let found = if lines.is_empty() {
                words::NOT_FOUND.to_owned()
            } else {
                lines.join("\n")
            };
            let left = room.saturating_sub(found.chars().count());
            format!("{found}\n\n{}", elements_block(v, left))
        }
        Mode::Text => {
            let left = room.saturating_sub(s("text").chars().count());
            let elements = elements_block(v, left.max(ELEMENTS_ROOM.min(room)));
            let left = room.saturating_sub(elements.chars().count());
            format!("{}\n\n{elements}", text_block(v, left))
        }
    };
    format!("{head}\n\n{body}")
}

/// `read` with the arguments the model gave.
pub async fn read(page: &Page, mode: Mode, query: Option<&str>, from: u64) -> Result<String> {
    let q = if mode == Mode::Find { query } else { None };
    let v = scan(page, q, from).await?;
    Ok(render(&v, mode, from))
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    /// What the page's script says of a page with this text, read from `from` on.
    fn long(text: &str, labels: &[String], from: usize) -> Value {
        let all: Vec<u16> = text.encode_utf16().collect();
        let mut next = (from + MAX_TEXT).min(all.len());
        if next < all.len() && (0xD800..0xDC00).contains(&all[next - 1]) {
            next -= 1;
        }
        let last = labels.len().saturating_sub(1);
        let elements: Vec<Value> = labels
            .iter()
            .enumerate()
            // the page is scrolled to its end: the last one is in sight
            .map(|(i, l)| json!({ "id": i + 1, "tag": "a", "label": l, "near": last - i }))
            .collect();
        json!({
            "url": "http://x/", "title": "T", "text": String::from_utf16_lossy(&all[from..next]),
            "cut": next < all.len(), "next": next, "total": all.len(), "elements": elements,
            "tables": [labels.iter().map(|l| [l, l]).collect::<Vec<_>>()], "rows": labels.len(),
        })
    }

    proptest! {
        // INV-br-6
        #[test]
        fn a_long_page_is_never_cut_off_and_is_read_to_its_end(
            piece in "[a-z語😀 ]{1,40}",
            times in 1_usize..3_000,
            labels in prop::collection::vec("[a-z語]{1,120}", 1..250),
        ) {
            let text = piece.repeat(times);
            let (mut from, mut got) = (0, String::new());
            loop {
                let v = long(&text, &labels, from);
                let said = super::render(&v, Mode::Text, from as u64);
                prop_assert!(said.chars().count() <= MAX_RESULT_CHARS);
                let in_sight = format!("[{}] a", labels.len());
                prop_assert!(said.contains(&in_sight));
                let body = said.split_once("\n\n").map_or("", |(_, b)| b);
                let Some((_, on)) = body.split_once("from=") else {
                    got.push_str(&body[..body.rfind("\n\n").unwrap_or(0)]);
                    break;
                };
                got.push_str(&body[..body.find("\n…").unwrap_or(0)]);
                let n: String = on.chars().take_while(char::is_ascii_digit).collect();
                prop_assert!(n.parse::<usize>().unwrap() > from);
                from = n.parse().unwrap();
            }
            prop_assert!(got == text, "read {} of {}", got.len(), text.len());
            for mode in [Mode::Elements, Mode::Table, Mode::Find] {
                let said = super::render(&long(&text, &labels, 0), mode, 0);
                prop_assert!(said.chars().count() <= MAX_RESULT_CHARS);
            }
        }
    }

    fn render(v: &Value, mode: Mode) -> String {
        super::render(v, mode, 0)
    }

    fn sample() -> Value {
        json!({
            "url": "http://x/", "title": "T", "text": "Hello\nWorld", "cut": true, "more": 3,
            "next": 11, "total": 40, "rows": 300,
            "elements": [
                { "id": 1, "tag": "input", "kind": "text", "label": "Name", "value": "old" },
                { "id": 2, "tag": "input", "kind": "password", "label": "pass", "value": "", "masked": true },
                { "id": 3, "tag": "input", "kind": "checkbox", "label": "ok", "value": "on", "checked": false },
                { "id": 4, "tag": "select", "label": "Color", "value": "red", "options": ["Red", "Blue"] },
                { "id": 5, "tag": "a", "label": "Home", "href": "/" },
                { "id": 6, "tag": "button", "label": "Go", "disabled": true }
            ],
            "tables": [[["Item", "Price"], ["Tea", "3"]]],
            "found": ["a Tea line"]
        })
    }

    // FR-br-5
    #[test]
    fn a_password_is_shown_as_filled_and_never_as_its_value() {
        let text = render(&sample(), Mode::Elements);
        assert!(text.contains("[2] input password「pass」"));
        assert!(text.contains(words::FILLED));
        assert!(!text.contains("s3cret"));
        assert!(text.contains("[1] input text「Name」"));
        assert!(text.contains("old"));
    }

    #[test]
    fn each_mode_shows_its_own_part() {
        let v = sample();
        let text = render(&v, Mode::Text);
        assert!(text.contains("Hello") && text.contains("[5] a「Home」"));
        assert!(text.contains("from=11") && text.contains("40"), "{text}");
        assert!(text.contains(&words::more_elements(3)));
        let table = render(&v, Mode::Table);
        assert!(table.contains("Item | Price") && table.contains("Tea | 3"));
        // a long table says where it goes on, and its last part does not
        assert!(
            table.contains("from=60") && table.contains("300"),
            "{table}"
        );
        assert!(!super::render(&v, Mode::Table, 240).contains("from="));
        let find = render(&v, Mode::Find);
        assert!(find.contains("a Tea line"));
        assert!(!render(&v, Mode::Elements).contains("Hello"));
        assert_eq!(Mode::parse(Some("find")), Mode::Find);
        assert_eq!(Mode::parse(Some("nope")), Mode::Text);
        assert_eq!(Mode::parse(None), Mode::Text);
    }

    #[test]
    fn a_page_without_elements_or_tables_says_so() {
        let v = json!({ "url": "u", "title": "t", "text": "", "elements": [], "tables": [] });
        assert!(render(&v, Mode::Elements).contains(words::NO_ELEMENTS));
        assert!(render(&v, Mode::Table).contains(words::NO_TABLES));
        assert!(render(&v, Mode::Find).contains(words::NOT_FOUND));
    }
}
