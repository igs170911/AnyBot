//! What the tools of `/review` say to the model.

use super::super::{Changed, Changes};

pub const READ_CHANGES: &str =
    "讀這段對話改過的程式：每個檔案改了哪幾行，前面是行號，+ 是現在的，- 是已經刪掉的。";
pub const READ_CHANGES_PATH: &str = "只看一個檔案；不填就全部";
pub const MARK_CHANGE: &str =
    "在改動的一行標出找到的錯，使用者會在「改動」那一行看到。只標確定會出錯的，一次標一個。";
pub const MARK_LINE: &str = "read_changes 裡的行號";
pub const MARK_GONE: &str = "標的是已經刪掉的行（- 的那種）";
pub const MARK_TEXT: &str = "什麼情況下會怎樣錯、怎麼改，一兩句";
pub const NO_CHANGES: &str =
    "這段對話還沒有改到專案的檔案，沒有東西可以檢查。只看得到這段對話開始以後的改動。";
pub const CHANGE_NOT_SHOWN: &str =
    "（不是文字，或改動太長，這裡看不到內容；用 read_file 讀現在的樣子。）";
pub const MARKED: &str = "標好了";
pub const MARKS_FULL: &str = "標得太多了，沒有再標。留最嚴重的，其他的寫在回答裡。";

pub fn changed_files(all: &Changes) -> String {
    let n = all.files.len();
    let more = if all.more > 0 {
        format!("，另外 {} 個太多了沒列", all.more)
    } else {
        String::new()
    };
    let names: Vec<&str> = all
        .files
        .iter()
        .map(|f: &Changed| f.path.as_str())
        .collect();
    format!("改了 {n} 個檔案{more}：{}", names.join("、"))
}

pub fn changes_unread(why: &str) -> String {
    format!("讀不到改動：{why}")
}

pub fn not_changed(path: &str, names: &[&str]) -> String {
    format!(
        "{path} 不在這段對話改過的檔案裡。改過的有：{}",
        names.join("、")
    )
}

pub fn no_such_line(path: &str, no: u32, near: &[u32]) -> String {
    let near: Vec<String> = near.iter().map(u32::to_string).collect();
    format!(
        "沒有標：{path} 的第 {no} 行不在改動裡。改到的行：{}",
        near.join("、")
    )
}
