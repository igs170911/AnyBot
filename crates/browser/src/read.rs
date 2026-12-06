//! `read`: the page's text, its tables, a search in it, and the elements a
//! tool can act on, each with a number that stays the same on later reads of
//! the same page (FR-br-5, NFR-br-6).

use serde_json::{Value, json};

use crate::error::Result;
use crate::page::Page;
use crate::words;

/// Most characters of page text handed over (FR-br-5).
pub const MAX_TEXT: usize = 20_000;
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
pub async fn scan(page: &Page, query: Option<&str>) -> Result<Value> {
    page.script(SCRIPT, &scan_opts(query)).await
}

/// The options the scan script takes.
pub(crate) fn scan_opts(query: Option<&str>) -> Value {
    json!({ "maxText": MAX_TEXT, "maxEls": MAX_ELEMENTS, "query": query })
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

fn elements_block(v: &Value) -> String {
    let list: Vec<String> = v
        .get("elements")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(element_line).collect())
        .unwrap_or_default();
    let more = v.get("more").and_then(Value::as_u64).unwrap_or(0);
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

fn tables_block(v: &Value) -> String {
    let tables = v.get("tables").and_then(Value::as_array);
    let Some(tables) = tables.filter(|t| !t.is_empty()) else {
        return words::NO_TABLES.to_owned();
    };
    let mut out = Vec::new();
    for (i, t) in tables.iter().enumerate() {
        out.push(words::table_head(i + 1));
        for row in t.as_array().into_iter().flatten() {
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

/// What the model reads for a scan result in `mode`.
pub fn render(v: &Value, mode: Mode) -> String {
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("");
    let head = words::page_head(s("url"), s("title"));
    let body = match mode {
        Mode::Elements => elements_block(v),
        Mode::Table => tables_block(v),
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
            format!("{found}\n\n{}", elements_block(v))
        }
        Mode::Text => {
            let cut = v.get("cut").and_then(Value::as_bool) == Some(true);
            let note = if cut {
                format!("\n{}", words::TEXT_CUT)
            } else {
                String::new()
            };
            format!("{}{note}\n\n{}", s("text"), elements_block(v))
        }
    };
    format!("{head}\n\n{body}")
}

/// `read` with the arguments the model gave.
pub async fn read(page: &Page, mode: Mode, query: Option<&str>) -> Result<String> {
    let q = if mode == Mode::Find { query } else { None };
    let v = scan(page, q).await?;
    Ok(render(&v, mode))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        json!({
            "url": "http://x/", "title": "T", "text": "Hello\nWorld", "cut": true, "more": 3,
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
        assert!(text.contains(words::TEXT_CUT));
        assert!(text.contains(&words::more_elements(3)));
        let table = render(&v, Mode::Table);
        assert!(table.contains("Item | Price") && table.contains("Tea | 3"));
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
