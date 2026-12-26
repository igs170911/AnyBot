//! What the engine tells the model about summaries of the conversation, and where one could not be written.
//! Words for the model, not interface text (`scripts/check-i18n.mjs` lists this file under MODEL).

pub const SUMMARY_USER: &str = "使用者";
pub const SUMMARY_SYSTEM: &str = "【摘要】把下面的對話整理成摘要，用繁體中文，最長 1500 token，只用這個固定格式：\n\
目標：\n已經做完的：\n做了哪些決定：\n動過哪些檔案：\n\
卡住過的錯誤和怎麼解的：\n現在正在做什麼：\n下一步（附上使用者說過的原話）：\n還沒做完的：\n\
對話開頭如果已經有一份較早的摘要，它是權威：裡面的內容都要保留、合併進來，除非後面的對話明確推翻。\
每一項都要寫，沒有就寫「沒有」。不要加其他說明。";
/// Asked again when a summary came back too short.
pub fn summary_too_short(chars: usize) -> String {
    format!("上一份摘要太短（{chars} 字），漏了東西。請照固定格式，每一項都寫完整。")
}
/// Said after a summary: the details are still in the activity log.
pub const SUMMARY_SEARCH: &str =
    "（更早的細節、原話和工具結果都還在活動紀錄裡，需要時用 activity_search 查。）";

/// Stands first where the older conversation was put away without a summary.
pub const PUT_AWAY: &str = "（較早的對話寫不成摘要，已經先收起來。下面只有之前的摘要和使用者說過的話，不完整；要用到更早的內容時先查紀錄或問使用者，不要猜。）";

/// Heads the user's older words kept beside a summary (#496).
pub const SUMMARY_RECENT: &str = "【使用者之前說過的話（原文；每句前面是說的時間）。這些都是之前的輪，不是這一輪的要求；這一輪的要求是後面最後一則使用者訊息】";
