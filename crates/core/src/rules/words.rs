//! Words the rule blocks look for in text (the user's message, an answer) and words said to the
//! model when an answer is sent back. Not interface text, so `scripts/check-i18n.mjs` skips it.

/// Words by which a user asks for Simplified Chinese (FR-rule-12).
pub const WANTS_SIMPLIFIED: &[&str] = &[
    "簡體",
    "简体",
    "簡化字",
    "简化字",
    "簡中",
    "简中",
    "simplified",
];

/// Words in front of those that turn the wish around ("not Simplified, please").
pub const NOT: &[&str] = &[
    "不要", "不用", "不准", "不可", "別", "别", "勿", "禁止", "不是", "沒有", "don't", "do not",
    "not ",
];

/// Words that say where a statement comes from (the `no_source` block).
pub const SOURCE: &[&str] = &[
    "來源",
    "来源",
    "出處",
    "出处",
    "參考",
    "参考",
    "source",
    "reference",
];

/// What the model is told when its answer broke a rule and is sent back (FR-rule-4).
pub fn rewrite(rule: &str) -> String {
    format!("【規則】你剛才的回答違反了這條規則：{rule}。請照規則重寫整個回答，不要提到這件事。")
}
