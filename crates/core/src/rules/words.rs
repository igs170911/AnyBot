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

/// "Passed" as Taiwan writes it, and in Simplified (`chinese.rs`).
pub const PASS: &str = "通過";
pub const PASS_SIMPLIFIED: &str = "通过";

/// What stands before it when it says that something passed.
pub const PASS_AFTER: &[&str] = &[
    "測試", "测试", "檢查", "检查", "驗證", "验证", "審核", "审核", "編譯", "编译", "全部", "全數",
    "全数", "都", "沒", "没", "沒有", "没有", "未", "已", "已經", "已经", "個", "个", "項", "项",
    "條", "条",
];

/// What stands after it then.
pub const PASS_BEFORE: &[&str] = &[
    "測試", "测试", "檢查", "检查", "驗證", "验证", "審核", "审核", "考試", "考试", "率",
];

/// A letter that ends it: nothing comes after that it could be a means of.
pub const PASS_ENDS: &[char] = &['了', '的', '嗎', '吗'];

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

/// What the model is told when the answer reports a change nobody looked at again.
pub const VERIFY_HINT: &str = "【規則】你改了東西，但之後沒有回頭確認結果。現在用工具看一次（截圖、讀頁面、讀回檔案、跑一次指令；畫面上的改動截圖時加 show 放進對話），確認對了再回報，回報時附上你看到的證據；真的沒辦法確認，就在最後一行寫「沒驗證：…」。不要提到這條規則。";

/// The system text and the user text of the question that asks the model whether a rule applies
/// to an answer (the last resort block, FR-rule-3).
pub fn model_question(criterion: &str, answer: &str) -> (String, String) {
    (
        "你是檢查員。只回答 YES 或 NO，不要多說。".to_owned(),
        format!("條件：{criterion}\n\n回答：\n{answer}\n\n這個回答符合條件嗎？"),
    )
}

/// Whether the model's answer to [`model_question`] says yes.
pub fn model_says_yes(answer: &str) -> bool {
    let a = answer.trim().to_lowercase();
    a.starts_with("yes") || a.starts_with('是') || a.starts_with("符合")
}

/// How an answer says that something was not checked (FR-rule-18).
pub const UNVERIFIED_SAID: &[&str] = &["沒驗證：", "沒驗證:"];

/// Chinese phrases signalling a tool failed due to stale screen/file state.
pub const ERR_STALE_ZH: &[&str] = &[
    "畫面變了",
    "已過期",
    "已變動",
    "版本衝突",
    "不是唯一",
    "找不到這段文字",
    "對不上",
];

/// Chinese phrases signalling a tool was blocked by permission or policy.
pub const ERR_PERMISSION_ZH: &[&str] =
    &["被拒絕", "沒有權限", "無權限", "禁止", "不允許", "規則擋"];

/// Chinese phrases signalling a transient timeout or network interruption.
pub const ERR_TRANSIENT_ZH: &[&str] =
    &["逾時", "超時", "連線中斷", "連線失敗", "暫時無法", "太頻繁"];

/// Chinese phrases signalling a missing file, tool, bot, machine or element.
pub const ERR_NOT_FOUND_ZH: &[&str] = &["找不到", "沒有這個", "沒有叫", "不存在"];

/// Chinese phrases signalling invalid or malformed tool arguments.
pub const ERR_INVALID_ARGS_ZH: &[&str] = &["參數不是合法的", "缺少參數", "需要 bot", "格式不正確"];

#[cfg(test)]
mod tests {
    use super::{model_question, model_says_yes, rewrite};

    #[test]
    fn model_answer_and_rewrite_helpers_match_expected_format() {
        assert!(model_says_yes("YES"));
        assert!(model_says_yes("是的"));
        assert!(model_says_yes("符合條件"));
        assert!(!model_says_yes("NO"));
        assert!(rewrite("不可用簡體").contains("不可用簡體"));
        let (sys, usr) = model_question("c", "a");
        assert!(sys.contains("YES") && usr.contains("條件：c"));
    }
}
