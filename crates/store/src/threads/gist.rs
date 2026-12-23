//! The one line that stands for a message where there is room for one (the Bot list, 「現在」).

/// A line that only leads to what follows it: 「整理好了：」, `## 結論`, a fence, a rule, a table's row.
fn leads_on(line: &str) -> bool {
    let bare = line.trim_end_matches(['*', '_', ' ']);
    bare.is_empty()
        || bare.ends_with(['：', ':'])
        || bare.starts_with('#')
        || bare.starts_with("```")
        || bare.starts_with("~~~")
        || bare.starts_with('|')
        || bare
            .chars()
            .all(|c| matches!(c, '-' | '*' | '_' | '=' | ' '))
}

/// The first line of `text` that says something by itself; the first line with words when every
/// line only leads on. What is inside a code block never counts, unless there is nothing else.
pub(super) fn gist(text: &str) -> &str {
    let mut code = false;
    let mut first = "";
    for line in text.lines().map(str::trim) {
        if line.is_empty() {
            continue;
        }
        if first.is_empty() {
            first = line;
        }
        if line.starts_with("```") || line.starts_with("~~~") {
            code = !code;
            continue;
        }
        if !code && !leads_on(line) {
            return line;
        }
    }
    first
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::gist;

    #[test]
    fn the_line_that_says_something_wins() {
        for (text, want) in [
            (
                "整理好了：\n\n- 第一件：下午三點前回覆客戶\n- 第二件",
                "- 第一件：下午三點前回覆客戶",
            ),
            ("## 結論\n\n先買 **A 款**。", "先買 **A 款**。"),
            ("\n\n好。", "好。"),
            ("**重點：**\n營收成長 12%", "營收成長 12%"),
            ("```rust\nlet a = 1;\n```\n這樣就能跑。", "這樣就能跑。"),
            (
                "| A | B |\n|---|---|\n| 1 | 2 |\n\nA 比較便宜",
                "A 比較便宜",
            ),
            ("做完了：", "做完了："),
            ("```\ncode\n```", "```"),
            ("", ""),
        ] {
            assert_eq!(gist(text), want, "{text}");
        }
    }

    proptest! {
        // a message with words never shows as an empty line, and what shows is a line of it
        #[test]
        fn it_is_always_a_line_of_the_message(text in "[ a:：#|`\\-\n好]{0,40}") {
            let g = gist(&text);
            prop_assert!(text.lines().any(|l| l.trim() == g) || g.is_empty());
            prop_assert_eq!(g.is_empty(), text.trim().is_empty());
        }
    }
}
