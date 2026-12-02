//! Text the engine writes for the model: tool descriptions and results, the
//! summary, title and stuck prompts, hints. Not shown as interface text, so it
//! is not translated through the catalog (`scripts/check-i18n.mjs` skips it).

pub const NOW_DESC: &str = "取得現在的日期和時間（UTC）。";
pub const WAIT_DESC: &str = "等待幾秒再繼續（最多 600 秒），例如等網頁或程式跑完。";
pub const WAIT_SECONDS: &str = "要等幾秒";
pub const WAIT_BAD_SECONDS: &str = "seconds 要是不小於 0 的數字";
pub const WAIT_STOPPED: &str = "等待被停止了";
pub const READ_RESULT_DESC: &str =
    "重新讀取一個已收起的工具結果。給結果的編號（收起的結果上寫著「編號 #數字」）。";
pub const READ_RESULT_ID: &str = "結果的編號";
pub const READ_RESULT_BAD_ID: &str = "id 要是整數";

pub fn waited(s: f64) -> String {
    format!("等了 {s} 秒")
}
pub fn result_not_found(id: u64) -> String {
    format!("找不到編號 #{id} 的結果")
}

pub const CLIPPED: &str = "…（太長，後面的省略了）";

pub const STOPPED: &str = "已停止";
pub const BAD_JSON: &str = "參數不是合法的 JSON，請重新呼叫";
pub fn no_such_tool(name: &str) -> String {
    format!("沒有這個工具：{name}")
}
pub fn denied(why: &str) -> String {
    format!("被拒絕：{why}")
}

pub const TITLE_ASK: &str =
    "請用不超過 20 個字，替下面這段對話取一個標題。只回標題本身，不要引號、句號或說明。";
pub fn title_input(question: &str, answer: &str) -> String {
    format!("使用者：{question}\n\n回答：{answer}")
}

pub fn group_note(group: &str, members: &str, me: &str) -> String {
    format!(
        "你在群組聊天「{group}」裡，成員有：{members}。你是 {me}。\n\
         對話裡標【使用者】的是真人使用者說的話，標【成員名字】的是其他成員的回答。\
         你要回答的是使用者；不要把其他成員當成提問的人，也不要替別人說話。\n\
         一般回答不要寫 @。只有真的要請另一位成員接手時，才在回答最後另起一行，用「@名字」開頭寫交給他做什麼。"
    )
}
pub const MEMBER_SEPARATOR: &str = "、";

pub fn environment(date: &str) -> String {
    format!("【環境】今天的日期是 {date}（UTC）。")
}

pub const SUMMARY_USER: &str = "使用者";
pub const SUMMARY_SYSTEM: &str = "【摘要】把下面的對話整理成摘要，用繁體中文，最長 1500 token，只用這個固定格式：\n\
目標：\n已經做完的：\n做了哪些決定：\n動過哪些檔案：\n還沒做完的：\n\
對話開頭如果已經有一份摘要，把它合併進來。不要加其他說明。";

pub const STUCK_ASK: &str = "你卡住了（一直重複同樣的動作或錯誤）。現在不要再呼叫工具，整理一下，\
只回一個 JSON 物件，不要其他文字：\
{\"summary\":\"卡在哪\",\"tried\":\"試過什麼\",\"why\":\"為什麼沒用\",\
\"methods\":[\"真的不一樣的方法 1\",\"方法 2\",\"方法 3（可省略）\"],\"need\":\"需要使用者幫什麼，沒有就留空\"}";
pub fn hint_method(letter: char, method: &str) -> String {
    format!("用方法 {letter}：{method}")
}
pub fn hint_teach(text: &str) -> String {
    format!("使用者教你怎麼做：{text}")
}
pub const HINT_CONTINUE: &str = "請繼續，這次換一個做法。";
