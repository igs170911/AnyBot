//! The building blocks a rule is made of (FR-rule-3): each one a condition on a text and, for
//! some, a way to fix it. Written once and tested once; a rule only gives them values.

use regex::{Regex, RegexBuilder};

use super::shield::{map_open, shield};
use super::words;
use super::{Ctx, TextRule};
use crate::chinese::{has_simplified, to_taiwan};

/// The condition blocks, in the order the rule page offers them.
pub const CONDITIONS: &[&str] = &[
    "simplified",
    "emoji",
    "contains",
    "pattern",
    "length",
    "no_source",
    "unverified",
    "model",
];

/// Blocks that can also fix what they found.
pub const FIXABLE: &[&str] = &["simplified", "emoji", "contains", "pattern"];

/// Words of a value written as a list: split at `|`, commas and new lines; `*` means none.
pub fn list(param: &str) -> Vec<String> {
    param
        .split(['|', ',', '\n', '，', '、'])
        .map(str::trim)
        .filter(|w| !w.is_empty() && *w != "*")
        .map(str::to_owned)
        .collect()
}

/// Whether the user's message asks for Simplified Chinese and not the other way round.
pub fn wants_simplified(user: &str) -> bool {
    let low = user.to_lowercase();
    words::WANTS_SIMPLIFIED.iter().any(|w| {
        low.match_indices(w).any(|(i, _)| {
            let mut start = i.saturating_sub(18);
            while !low.is_char_boundary(start) {
                start -= 1;
            }
            let before = &low[start..i];
            !words::NOT.iter().any(|n| before.contains(n))
        })
    })
}

fn is_emoji(c: char) -> bool {
    matches!(c,
        '\u{1F000}'..='\u{1FAFF}' | '\u{2600}'..='\u{27BF}' | '\u{2B50}' | '\u{2B55}'
        | '\u{231A}' | '\u{231B}' | '\u{23E9}'..='\u{23F3}' | '\u{FE0F}' | '\u{200D}' | '\u{20E3}')
}

fn regex(pattern: &str) -> Result<Regex, &'static str> {
    RegexBuilder::new(pattern)
        .size_limit(1 << 20)
        .build()
        .map_err(|_| "bad_pattern")
}

/// The regular expression a `contains` or `pattern` rule looks for.
pub fn pattern_of(cond: &str, param: &str) -> Result<Regex, &'static str> {
    if cond == "pattern" {
        return regex(param);
    }
    let alts: Vec<String> = list(param).iter().map(|w| regex::escape(w)).collect();
    if alts.is_empty() {
        return Err("bad_target");
    }
    regex(&format!("(?i)(?:{})", alts.join("|")))
}

fn open_text(text: &str, keep: &[String]) -> Vec<String> {
    shield(text, keep)
        .into_iter()
        .filter(|s| !s.shielded)
        .map(|s| s.text)
        .collect()
}

fn has_source(text: &str) -> bool {
    let low = text.to_lowercase();
    low.contains("http://")
        || low.contains("https://")
        || words::SOURCE.iter().any(|w| low.contains(w))
}

/// Whether the text meets the rule's condition.
pub fn matches(rule: &TextRule, text: &str, ctx: &Ctx<'_>) -> Result<bool, &'static str> {
    Ok(match rule.cond.as_str() {
        "simplified" => {
            !wants_simplified(ctx.user)
                && open_text(text, &list(&rule.param))
                    .iter()
                    .any(|t| has_simplified(t))
        }
        "emoji" => open_text(text, &[]).iter().any(|t| t.chars().any(is_emoji)),
        "contains" | "pattern" => pattern_of(&rule.cond, &rule.param)?.is_match(text),
        "length" => {
            let max: usize = rule.param.trim().parse().map_err(|_| "bad_target")?;
            text.chars().count() > max
        }
        "no_source" => {
            let min: usize = rule.param.trim().parse().unwrap_or(200);
            text.chars().count() > min && !has_source(text)
        }
        "unverified" => ctx.unverified,
        // asked of the Bot's model by the turn, not decided here
        "model" => false,
        _ => return Err("bad_action"),
    })
}

/// The text with what the rule found fixed; `Err` when the rule cannot fix.
pub fn fix(rule: &TextRule, text: &str, ctx: &Ctx<'_>) -> Result<String, &'static str> {
    match rule.cond.as_str() {
        "simplified" if wants_simplified(ctx.user) => Ok(text.to_owned()),
        "simplified" => Ok(map_open(text, &list(&rule.param), to_taiwan)),
        "emoji" => Ok(map_open(text, &[], |t| {
            t.chars().filter(|c| !is_emoji(*c)).collect()
        })),
        "contains" | "pattern" => {
            let re = pattern_of(&rule.cond, &rule.param)?;
            Ok(map_open(text, &[], |t| {
                re.replace_all(t, rule.replace.as_str()).into_owned()
            }))
        }
        _ => Err("bad_how"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(cond: &str, param: &str, replace: &str) -> TextRule {
        TextRule {
            id: 1,
            phase: "reply".into(),
            cond: cond.into(),
            param: param.into(),
            how: "fix".into(),
            replace: replace.into(),
            note: String::new(),
        }
    }

    const NONE: Ctx<'static> = Ctx {
        user: "",
        unverified: false,
    };

    #[test]
    fn simplified_is_found_and_fixed_outside_code() {
        // FR-rule-11
        let r = rule("simplified", "*", "");
        assert!(matches(&r, "这是软件", &NONE).unwrap());
        assert!(!matches(&r, "這是軟體", &NONE).unwrap());
        assert!(!matches(&r, "`这是` code", &NONE).unwrap());
        assert_eq!(
            fix(&r, "这是软件 `这` ok", &NONE).unwrap(),
            "這是軟體 `这` ok"
        );
        let keep = rule("simplified", "软件", "");
        assert_eq!(fix(&keep, "这是软件", &NONE).unwrap(), "這是软件");
    }

    #[test]
    fn asking_for_simplified_switches_it_off_unless_negated() {
        // FR-rule-12
        assert!(wants_simplified("幫我寫簡體文案"));
        assert!(wants_simplified("write it in Simplified Chinese"));
        assert!(!wants_simplified("寫文案，不要簡體"));
        assert!(!wants_simplified("你好"));
        let r = rule("simplified", "*", "");
        let ctx = Ctx {
            user: "幫我寫简体文案",
            unverified: false,
        };
        assert!(!matches(&r, "这是软件", &ctx).unwrap());
        assert_eq!(fix(&r, "这是软件", &ctx).unwrap(), "这是软件");
    }

    // FR-rule-3
    #[test]
    fn the_other_blocks() {
        assert_eq!(
            fix(&rule("emoji", "*", ""), "好 😀 的", &NONE).unwrap(),
            "好  的"
        );
        assert_eq!(
            fix(&rule("contains", "foo|bar", "X"), "Foo and bar", &NONE).unwrap(),
            "X and X"
        );
        assert_eq!(
            fix(&rule("pattern", r"\d+", "#"), "a 12 b 3", &NONE).unwrap(),
            "a # b #"
        );
        assert!(matches(&rule("length", "3", ""), "abcd", &NONE).unwrap());
        assert!(!matches(&rule("length", "4", ""), "abcd", &NONE).unwrap());
        let src = rule("no_source", "10", "");
        assert!(matches(&src, "a long answer with no way to check it", &NONE).unwrap());
        assert!(!matches(&src, "a long answer, see https://x.org/a", &NONE).unwrap());
        assert_eq!(
            matches(&rule("pattern", "(", ""), "a", &NONE),
            Err("bad_pattern")
        );
        assert_eq!(fix(&rule("length", "3", ""), "abcd", &NONE), Err("bad_how"));
    }

    #[test]
    fn a_request_far_after_multibyte_text_is_still_found_and_a_negation_blocks_it() {
        let far = format!("a{}b請用簡體", "請".repeat(7));
        assert!(wants_simplified(&far));
        assert!(!wants_simplified("請不要用簡體"));
        assert!(!wants_simplified("hello"));
    }

    #[test]
    fn broken_or_unknown_rules_report_their_reason_and_model_never_matches() {
        assert_eq!(
            matches(&rule("contains", "*", ""), "text", &NONE),
            Err("bad_target")
        );
        assert_eq!(
            matches(&rule("length", "many", ""), "text", &NONE),
            Err("bad_target")
        );
        assert_eq!(matches(&rule("model", "", ""), "text", &NONE), Ok(false));
        assert_eq!(
            matches(&rule("nonsense", "", ""), "text", &NONE),
            Err("bad_action")
        );
        let unverified = Ctx {
            user: "",
            unverified: true,
        };
        assert_eq!(
            matches(&rule("unverified", "", ""), "text", &unverified),
            Ok(true)
        );
        assert_eq!(
            matches(&rule("unverified", "", ""), "text", &NONE),
            Ok(false)
        );
    }
}
