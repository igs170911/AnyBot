//! Simplified to Traditional Chinese with OpenCC, shared by the memory's
//! full-text index and by the reply rules (FR-rule-11, NFR-mem-8).

use std::sync::OnceLock;

use ferrous_opencc::OpenCC;
use ferrous_opencc::config::BuiltinConfig;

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
    taiwan().map_or_else(|| text.to_owned(), |c| c.convert(text))
}

/// Whether `text` has a Simplified character in it.
pub fn has_simplified(text: &str) -> bool {
    to_traditional(text) != text
}

#[cfg(test)]
mod tests {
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
}
