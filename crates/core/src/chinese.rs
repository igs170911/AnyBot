//! Simplified to Traditional Chinese with OpenCC, shared by the memory's
//! full-text index and by the reply rules (FR-rule-11, NFR-mem-8).

use std::sync::OnceLock;

use ferrous_opencc::OpenCC;
use ferrous_opencc::config::BuiltinConfig;

use crate::rules::words::{PASS, PASS_AFTER, PASS_BEFORE, PASS_ENDS, PASS_SIMPLIFIED};

fn converter(
    config: BuiltinConfig,
    cell: &'static OnceLock<Option<OpenCC>>,
) -> Option<&'static OpenCC> {
    cell.get_or_init(|| OpenCC::from_config(config).ok())
        .as_ref()
}

fn chars_only() -> Option<&'static OpenCC> {
    static CELL: OnceLock<Option<OpenCC>> = OnceLock::new();
    converter(BuiltinConfig::S2t, &CELL)
}

fn taiwan() -> Option<&'static OpenCC> {
    static CELL: OnceLock<Option<OpenCC>> = OnceLock::new();
    converter(BuiltinConfig::S2twp, &CELL)
}

/// `text` with every Simplified character turned into Traditional (characters only).
pub fn to_traditional(text: &str) -> String {
    chars_only().map_or_else(|| text.to_owned(), |c| c.convert(text))
}

/// `text` in Traditional Chinese with Taiwan's words (for example the word for "software").
pub fn to_taiwan(text: &str) -> String {
    let Some(c) = taiwan() else {
        return text.to_owned();
    };
    let mut out = String::new();
    let mut from = 0;
    for at in passed(text) {
        out.push_str(&c.convert(&text[from..at]));
        out.push_str(PASS);
        from = at + PASS.len();
    }
    out.push_str(&c.convert(&text[from..]));
    out
}

/// Where `text` says that something passed (a test, a check). Taiwan says it with the same word;
/// OpenCC takes it for the mainland's "by means of", which needs something after it.
fn passed(text: &str) -> Vec<usize> {
    let ends = |rest: &str| match rest.chars().next() {
        None => true,
        Some(c) => PASS_ENDS.contains(&c) || !c.is_alphanumeric(),
    };
    let mut at: Vec<usize> = Vec::new();
    for word in [PASS, PASS_SIMPLIFIED] {
        at.extend(text.match_indices(word).map(|(i, _)| i).filter(|i| {
            let (before, rest) = (text[..*i].trim_end(), &text[*i + word.len()..]);
            ends(rest)
                || PASS_AFTER.iter().any(|w| before.ends_with(w))
                || PASS_BEFORE.iter().any(|w| rest.starts_with(w))
        }));
    }
    at.sort_unstable();
    at
}

/// Whether `text` has a Simplified character in it.
pub fn has_simplified(text: &str) -> bool {
    to_traditional(text) != text
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn simplified_becomes_traditional_and_traditional_stays() {
        assert_eq!(to_traditional("开放中文转换"), "開放中文轉換");
        assert!(has_simplified("联系电话"));
        assert!(!has_simplified("聯繫電話 hello"));
        assert_eq!(
            to_taiwan(&to_taiwan("软件")),
            to_taiwan("软件"),
            "twice is the same"
        );
        assert_eq!(to_taiwan("软件"), "軟體");
    }

    #[test]
    fn a_test_that_passed_still_passed() {
        for (said, kept) in [
            ("測試 1 個通過。", "測試 1 個通過。"),
            ("测试全部通过", "測試全部通過"),
            ("cargo test 通過了", "cargo test 通過了"),
            ("通過測試的軟件", "通過測試的軟體"),
            ("沒有通過 3 個", "沒有通過 3 個"),
            ("通过这个软件处理", "透過這個軟體處理"),
        ] {
            assert_eq!(to_taiwan(said), kept);
        }
    }

    proptest! {
        #[test]
        fn converting_twice_is_the_same(parts in prop::collection::vec(prop_oneof![
            Just("通過"), Just("通过"), Just("测试"), Just("软件"), Just("了"), Just("。"), Just(" "), Just("個"), Just("a"), Just("我"),
        ], 0..8)) {
            let once = to_taiwan(&parts.concat());
            prop_assert_eq!(to_taiwan(&once), once);
        }
    }
}
