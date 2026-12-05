//! What `propose_rule` tells the model: what it is for, which rung of the ladder a thing belongs
//! on, and what it is told after it proposed. Not interface text, so `scripts/check-i18n.mjs`
//! skips it.

pub const PROPOSE_DESC: &str = "提議一條「一定要／一定不」的規則（例如回答一律繁體、不用 emoji）：\
使用者在聊天裡按「好」才生效；你看不到也改不了已有的規則。\
只在使用者明講「以後一律…」「不要再…」，或同一件事糾正過你好幾次時用；一次性的錯誤不要提議。\
動作的安全（刪、寄、付款）是使用者的權限規則，不是你提議的；做法用 save_skill，事實用 remember；\
只有條件積木寫得出來的才用這個，選放得下的最強一層，why 寫為什麼放這一層。";
pub const PROPOSE_WHEN: &str = "simplified (value * or words to keep), emoji, contains (words split by |), pattern (regex), length (over n characters), no_source (a long answer without sources), model (last resort: a model judges value)";
pub const PROPOSE_VALUE: &str = "the words, pattern, length or condition sentence";
pub const PROPOSE_DO: &str = "fix (only simplified, emoji, contains, pattern), retry (you rewrite), ask (the user), flag (only mark)";
pub const PROPOSE_REPLACE: &str = "fix with contains or pattern: the replacement (empty deletes)";
pub const PROPOSE_MOMENT: &str =
    "reply (before sending, default), message (on the user's message), after (after a tool ran)";
pub const PROPOSE_WHY: &str = "one sentence on the card: why this rule and this rung";
pub const PROPOSE_EXAMPLE: &str = "the wrong text as it was; it becomes the rule's test";
pub const PROPOSE_NOTE: &str = "a short name for the rule";
pub const PROPOSE_NEEDS: &str = "propose_rule 需要 when、value、do";

/// What the model is told after a proposal was made.
pub fn proposed(merged: bool) -> String {
    if merged {
        "這條規則之前提議過、還在等使用者確認；這次的例子已經補進去。不要再提議，繼續原來的事。"
            .to_owned()
    } else {
        "已經把提議交給使用者，等他按「好」才生效。不要再提議，繼續原來的事。".to_owned()
    }
}

/// What the model is told when the rule is in force already.
pub const ALREADY: &str = "這條規則已經生效了，不用提議。";

/// What the model is told when the user turned the rule down before.
pub const TURNED_DOWN: &str = "使用者之前拒絕過這條規則，不要再提議。";

/// What the model is told when the rule makes no sense.
pub fn refused(code: &str) -> String {
    format!(
        "這條規則不能提議（{code}）：檢查 when、value、do、時機有沒有填對，以及 fix 是不是用在能修的積木上。"
    )
}
