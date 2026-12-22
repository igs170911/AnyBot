//! What the full-text index holds: Traditional Chinese (OpenCC), CJK cut into overlapping two-character grams, Latin words whole (FR-mem-13, NFR-mem-8).

use anybot_core::to_traditional;

/// Most terms one query is turned into.
const MAX_TERMS: usize = 40;

fn is_cjk(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{2FA1F}')
}

fn flush(run: &mut Vec<char>, out: &mut Vec<String>) {
    match run.len() {
        0 => {}
        1 => out.push(run[0].to_string()),
        _ => out.extend(run.windows(2).map(|w| w.iter().collect::<String>())),
    }
    run.clear();
}

/// The terms of `text`: two-character grams of each run of CJK, lower-case words of the rest.
pub fn terms(text: &str) -> Vec<String> {
    let text = to_traditional(text).to_lowercase();
    let mut out = Vec::new();
    let mut cjk: Vec<char> = Vec::new();
    let mut word = String::new();
    for c in text.chars() {
        if is_cjk(c) {
            if !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
            cjk.push(c);
        } else if c.is_alphanumeric() {
            flush(&mut cjk, &mut out);
            word.push(c);
        } else {
            flush(&mut cjk, &mut out);
            if !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
        }
    }
    flush(&mut cjk, &mut out);
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// How many words `text` has: each CJK character is one, each run of other letters and digits is one.
pub fn words(text: &str) -> usize {
    let mut n = 0;
    let mut inside = false;
    for c in text.chars() {
        let part = c.is_alphanumeric() && !is_cjk(c);
        n += usize::from(is_cjk(c) || (part && !inside));
        // "I'm" is one word
        inside = part || (inside && matches!(c, '\'' | '\u{2019}'));
    }
    n
}

/// What the index holds for these parts of a chunk (its note's title, its heading, its text).
pub fn index_text(parts: &[&str]) -> String {
    parts
        .iter()
        .flat_map(|p| terms(p))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The distinct terms of a query, in order of first use.
pub fn query_terms(query: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<String> = terms(query)
        .into_iter()
        .filter(|t| seen.insert(t.clone()))
        .collect();
    out.truncate(MAX_TERMS);
    out
}

/// The FTS5 expression that finds any of `terms`; `None` when there is nothing to look for.
pub fn match_expr(terms: &[String]) -> Option<String> {
    if terms.is_empty() {
        return None;
    }
    Some(
        terms
            .iter()
            .map(|t| format!("\"{}\"", t.replace('"', "")))
            .collect::<Vec<_>>()
            .join(" OR "),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cjk_is_cut_into_overlapping_pairs_and_words_stay_whole() {
        assert_eq!(
            terms("王小明 works at A公司"),
            ["王小", "小明", "works", "at", "a", "公司"]
        );
        assert_eq!(terms("0988-111-222"), ["0988", "111", "222"]);
        assert_eq!(terms("我"), ["我"], "a lone character is kept");
        assert_eq!(
            terms("電話，合約"),
            ["電話", "合約"],
            "punctuation ends a run"
        );
    }

    #[test]
    fn words_are_counted_the_same_way_in_every_language() {
        for (text, n) in [
            ("", 0),
            ("👍 !!", 0),
            ("謝謝", 2),
            ("我叫小明", 4),
            ("I'm vegan", 2),
            ("OK，謝謝", 3),
            ("my name is Ken", 4),
        ] {
            assert_eq!(words(text), n, "{text}");
        }
    }

    #[test]
    fn simplified_and_traditional_make_the_same_terms() {
        // NFR-mem-8
        assert_eq!(terms("联系电话"), terms("聯繫電話"));
        assert_eq!(terms("合约"), terms("合約"));
    }

    #[test]
    fn a_query_is_a_quoted_or_of_distinct_terms() {
        let t = query_terms("電話 電話 phone");
        assert_eq!(t, ["電話", "phone"]);
        assert_eq!(match_expr(&t).as_deref(), Some("\"電話\" OR \"phone\""));
        assert_eq!(match_expr(&query_terms("，。")), None);
        assert_eq!(index_text(&["王小明", "Tea"]), "王小 小明 tea");
    }
}
