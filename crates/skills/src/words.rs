//! Text of the skills for the model: the `use_skill` tool and the answers it gives.

pub const USE_DESC: &str = "讀一個技能的做法（SKILL.md 全文）。名稱要和提示詞裡列的完全相同。";
pub const USE_NAME: &str = "技能名稱，和清單裡的完全相同（不分大小寫）";
pub const USE_FILE: &str = "要讀的隨附檔，例如 references/guide.md；不寫就讀 SKILL.md";
pub const USE_ARGS: &str = "要交給技能的參數（使用者在 /名稱 後面打的字）";

pub const NO_NAME: &str = "use_skill 需要 name";

/// Nothing by that name; list what the Bot knows.
pub fn not_found(name: &str, known: &[String]) -> String {
    if known.is_empty() {
        return format!("沒有「{name}」這個技能，你目前沒有會的技能。");
    }
    format!("沒有「{name}」這個技能，你會的有：{}", known.join("、"))
}

/// The file is not in the skill.
pub fn no_file(name: &str, file: &str, files: &[String]) -> String {
    format!(
        "技能 {name} 沒有「{file}」這個檔。有的檔：{}",
        files.join("、")
    )
}

/// A file too big to hand over: where it is on disk.
pub fn file_too_big(file: &str, size: usize, path: &str) -> String {
    format!("{file} 有 {size} 位元組，太大不直接給你；檔案在 {path}，要看的話用讀檔工具。")
}

/// A file that is not text: where it is on disk.
pub fn binary_file(file: &str, path: &str) -> String {
    format!("{file} 不是文字檔；檔案在 {path}。")
}

/// The note under SKILL.md when the skill has files: where they are.
pub fn files_note(dir: &str, files: &[String]) -> String {
    format!(
        "\n\n---\n（技能的檔案放在 {dir}\n隨附檔：{}\n要讀其中一個，再呼叫 use_skill 帶 file；要跑腳本，用 shell 並照權限閘的規則。）",
        files.join("、")
    )
}

/// A cache folder that could not be made; the text is still given.
pub const CACHE_FAILED: &str = "（技能的檔案放不到硬碟上，所以現在只能讀文字，不能跑裡面的腳本）";

/// The arguments, added at the end of a skill that has no place for them.
pub fn appended_arguments(args: &str) -> String {
    format!("\n\n參數：{args}")
}
