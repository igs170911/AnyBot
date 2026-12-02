//! Text the built-in tools write for the model (not interface text, so it is
//! not translated through the catalog; `scripts/check-i18n.mjs` skips it).

pub const NOW_DESC: &str = "取得現在的日期和時間（UTC）。";
pub const WAIT_DESC: &str = "等待幾秒再繼續（最多 600 秒），例如等網頁或程式跑完。";
pub const WAIT_NOTES: &[crate::Note] = &[crate::Note::with(
    &["terminal"],
    "等背景指令時，先用 terminal 看畫面，比乾等準。",
)];
pub const WAIT_SECONDS: &str = "要等幾秒";
pub const WAIT_BAD_SECONDS: &str = "seconds 要是不小於 0 的數字";
pub const WAIT_STOPPED: &str = "等待被停止了";

pub fn waited(s: f64) -> String {
    format!("等了 {s} 秒")
}

pub const CLIPPED: &str = "…（太長，後面的省略了）";

pub const NO_CHECKER: &str = "沒有權限閘可以核對";

pub fn refused_permit(why: &str) -> String {
    format!("這個動作的允許憑證不對（{why}），沒有執行。不要重試同一個呼叫。")
}

pub const NO_GATE: &str = "沒有權限閘，這個動作不能執行";

pub const WITHHELD: &str = "（秘密打不開，沒辦法檢查這個結果裡有沒有秘密，所以不給你看）";

/// A field that does not fit: which, what it wants, what came.
pub fn bad_arg(path: &str, want: &str, got: &serde_json::Value) -> String {
    let mut shown = got.to_string();
    if shown.chars().count() > 80 {
        shown = format!("{}…", shown.chars().take(80).collect::<String>());
    }
    let field = if path.is_empty() {
        "參數".to_owned()
    } else {
        format!("參數 {path} ")
    };
    format!("{field}要是{want}，收到的是 {shown}。照工具說明的格式改好再叫一次。")
}

pub fn missing_arg(path: &str, want: &str) -> String {
    format!("缺少參數 {path}（要{want}）。補上再叫一次。")
}

pub fn one_of(list: &str) -> String {
    format!(" {list} 其中之一")
}

pub const WANT_OBJECT: &str = "物件";
pub const WANT_BOOL: &str = "true 或 false";
pub const WANT_INT: &str = "整數";
pub const WANT_NUMBER: &str = "數字";
pub const WANT_TEXT: &str = "文字";
pub const WANT_LIST: &str = "清單";

pub const NOTES_DESC: &str = "記下這段對話的計畫和進度（工作筆記）；每次寫完整的一份，取代上一份。";
pub const NOTES_NOTES: &[crate::Note] = &[
    crate::Note::plain("要做好幾步的事，先寫下計畫；做完一步就更新，打勾或刪掉做完的。"),
    crate::Note::plain(
        "對話太長被整理成摘要時，筆記會原文附回去，不會被摘掉；摘要容易漏的細節（決定、檔名、還沒做完的）記在這裡。",
    ),
    crate::Note::plain(
        "只記這段對話要用的：目標、待辦、做過的決定、卡住的地方；不要貼大段檔案內容。",
    ),
    crate::Note::plain("使用者在步驟裡看得到筆記；不要寫密碼和金鑰。"),
    crate::Note::plain("給空字串會清掉筆記。"),
];
pub const NOTES_ARG: &str = "完整的筆記（Markdown，例如「- [ ] 待辦」「- [x] 做完的」）";
pub const NOTES_KEPT: &str = "筆記記下了。";
pub const NOTES_CLEARED: &str = "筆記清掉了。";

pub fn notes_too_long(n: usize, max: usize) -> String {
    format!("筆記有 {n} 字，最多 {max} 字。只留計畫和進度，刪掉做完的細節再叫一次。")
}

pub fn notes_not_saved(why: &str) -> String {
    format!("筆記沒存上（{why}），再叫一次。")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_and_fields_are_filled_in() {
        assert_eq!(waited(1.5), "等了 1.5 秒");
        assert!(notes_too_long(4100, 4000).contains("4100 字，最多 4000 字"));
        assert!(notes_not_saved("disk").contains("（disk）"));
        let long = serde_json::json!("x".repeat(200));
        let said = bad_arg("a.b", WANT_TEXT, &long);
        assert!(said.starts_with("參數 a.b 要是文字") && said.contains('…'));
        assert!(bad_arg("", WANT_INT, &serde_json::json!(1)).starts_with("參數要是整數"));
    }
}
