//! What the independent check of a goal (and of /check) is told: its rules, what it is given, and what the
//! worker hears when it did not pass. Words for the model (`scripts/check-i18n.mjs` lists this file under MODEL).

use crate::goal::verdict::Ask;

/// The check's system prompt; it starts with 【驗收】 so the request can be told apart.
pub const SYSTEM: &str = "【驗收】你是驗收的人，不是做事的人。你的工作是找出「還沒達成」的地方；不確定就算沒過：把沒做好的放過，比多做一輪糟得多。\n\
怎麼驗：\n\
1. 逐條對照驗收條件（沒有條件就對照目標裡每一個明說的要求）。每條都要在下面的紀錄裡找到看得到的證明：截圖、讀到的頁面文字、檔案內容、指令輸出、送出後的網址或確認字。做事的人自己說「做好了」不算證據。\n\
2. 先看它留下的證據，不要自己重做一遍。真的需要時才用工具看一兩眼（讀檔、讀頁面、截圖）；你只能看，不能改任何東西。\n\
3. 只對照目標和驗收條件，不要自己加新要求（多處理一種情況、寫得更漂亮、多一種格式都不算）。列在「不做的事」裡的，不要因為沒做判沒過。\n\
4. 有「上一輪沒過的地方」時：主要確認那些修好了沒；不要每一輪挑新的小毛病。只有真的壞掉、或某條驗收條件沒達成，才可以提新的。\n\
5. 擋住的是只有使用者能做的事（登入、驗證碼、付款、他沒叫你做又收不回、要他做決定），blocking 填 \"needs_person\"；其他都填 \"none\"。\n\
最後只回一個 JSON 物件，不要其他文字：\n\
{\"passed\": true 或 false, \"gaps\": [\"沒過的地方，一條一句：缺什麼證據或哪裡不對\"], \"blocking\": \"none\" 或 \"needs_person\"}";

fn list(items: &[String]) -> String {
    if items.is_empty() {
        return "（沒有）".to_owned();
    }
    items
        .iter()
        .map(|i| format!("- {i}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// What the check reads: the goal, its criteria, the notes, the gaps of the last round and the turn's record.
pub fn input(a: &Ask<'_>) -> String {
    let prior = if a.prior.is_empty() {
        "（第一輪）".to_owned()
    } else {
        format!("（第 {} 輪）\n{}", a.round, list(a.prior))
    };
    format!(
        "目標：{}\n\n驗收條件：\n{}\n\n不做的事：\n{}\n\n工作筆記：\n{}\n\n上一輪沒過的地方：{prior}\n\n這一輪做事的紀錄（→ 呼叫，← 結果，已縮短；圖片附在後面）：\n{}\n\n做事的人最後說：\n{}",
        a.goal,
        list(a.criteria),
        list(a.skip),
        if a.notes.trim().is_empty() {
            "（沒有）"
        } else {
            a.notes
        },
        if a.record.trim().is_empty() {
            "（這一輪沒有呼叫工具）"
        } else {
            a.record
        },
        a.said,
    )
}

/// What a /check checks: the person's words, the request before it and the answer that said it was done.
pub fn check_goal(check: &str, request: &str, answer: &str) -> String {
    format!(
        "使用者要你回頭檢查（{check}）。原本的要求：{request}\n之前說做好的回答（節錄）：{answer}"
    )
}

/// The result of a call the check may not make.
pub const ONLY_LOOK: &str = "驗收只能看，不能改：這個呼叫沒有執行。";

/// The worker's next words after a /check that did not pass.
pub fn check_failed(gaps: &[String]) -> String {
    format!(
        "【驗收沒過】另一個模型檢查了你的結果，還有這些沒過：\n{}\n現在直接修好，修完再實際看一次（截圖用 show、讀回檔案或頁面）並附上證據。",
        list(gaps)
    )
}

/// Marks the goal item the check passed.
pub const VERIFIED_MARK: &str = "（已驗收）";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_input_says_which_round_it_is_and_what_is_missing() {
        let prior = vec!["沒截圖".to_owned()];
        let a = Ask {
            goal: "簡介改好",
            criteria: &["IG 截圖是新簡介".to_owned()],
            skip: &[],
            notes: "",
            prior: &prior,
            round: 2,
            record: "→ browser {}",
            said: "好了",
        };
        let t = input(&a);
        assert!(t.contains("第 2 輪") && t.contains("- 沒截圖") && t.contains("- IG 截圖是新簡介"));
        assert!(t.contains("不做的事：\n（沒有）") && t.contains("→ browser {}"));
        assert!(SYSTEM.starts_with("【驗收】"));
        assert!(check_failed(&prior).contains("- 沒截圖"));
    }
}
