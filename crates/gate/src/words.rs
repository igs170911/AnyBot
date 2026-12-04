//! What `propose_rule` tells the model: what it is for, which rung of the ladder a thing belongs
//! on, and what it is told after it proposed. Not interface text, so `scripts/check-i18n.mjs`
//! skips it.

pub const PROPOSE_DESC: &str = "提議一條「一定要／一定不」的規則（例如回答一律繁體、不用 emoji）。\
你呼叫它只是把提議交給使用者，使用者在聊天裡按「好」才生效；你看不到也改不了已經存在的規則。\
只在使用者明講「以後一律…」「不要再…」，或同一件事他糾正過你好幾次時才用；一次性的錯誤不要提議。\
放哪一層：動作的安全（刪、寄、付款）不是你提議的，那是使用者在權限規則設的；\
做事的手法用 save_skill；事實用 remember；只有「一定要／一定不」而且下面的條件積木寫得出來的，才用這個。\
提議時選放得下的最強一層，why 寫出為什麼放這一層。";
pub const PROPOSE_WHEN: &str = "條件積木：simplified（有簡體字，value 寫 * 或不要轉的詞）、emoji、\
contains（含這些詞，用 | 分開）、pattern（符合這個正規表示式）、length（超過幾個字）、\
no_source（長的回答沒附出處）、model（最後手段：請模型判斷 value 寫的條件）";
pub const PROPOSE_VALUE: &str = "積木的值：詞、樣式、字數或條件的句子";
pub const PROPOSE_DO: &str = "做法：fix 直接修（只有 simplified、emoji、contains、pattern 能修）、\
retry 擋下請你重寫、ask 問使用者、flag 只標記";
pub const PROPOSE_REPLACE: &str = "fix 用 contains 或 pattern 時，換成什麼（空的就是刪掉）";
pub const PROPOSE_MOMENT: &str =
    "時機：reply 回答送出前（預設）、message 收到使用者的訊息時、after 工具做完之後";
pub const PROPOSE_WHY: &str = "為什麼放這一層、為什麼是這條規則，一句話，會寫在確認卡上";
pub const PROPOSE_EXAMPLE: &str = "那則錯的回答（或訊息、工具結果）原文，會變成這條規則的測試案例";
pub const PROPOSE_NOTE: &str = "規則的短名字，好認";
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
