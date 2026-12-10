//! Text of the skills for the model: the `use_skill` tool and the answers it gives.

pub const USE_DESC: &str = "讀一個技能的做法（SKILL.md 全文）。名稱要和提示詞裡列的完全相同。";
pub const USE_NAME: &str = "as listed (any case)";
pub const USE_FILE: &str = "a bundled file, e.g. references/guide.md (default SKILL.md)";
pub const USE_ARGS: &str = "what the user typed after /name";

/// A manual skill the person did not call.
pub fn manual_only(name: &str) -> String {
    format!(
        "The skill {name} is only used when the person types /{name}. Do not use it on your own."
    )
}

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

pub const SAVE_DESC: &str = "把一套做法存成技能。只有使用者在聊天裡按「存」才會真的存進技能庫；\
你呼叫它只是把草稿交給使用者確認。使用者教過你、或你花了力氣才摸出可重複的做法時才用。";
pub const SAVE_NAME: &str = "short, no / or line break";
pub const SAVE_DESCRIPTION: &str = "one sentence: when to use it (the only line listed in prompts)";
pub const SAVE_INSTRUCTIONS: &str = "the method in Markdown: steps, pitfalls";
pub const SAVE_INVOKE: &str =
    "manual: only used when the person types /name, the Bot never picks it; default auto";
pub const SAVE_FILES: &str = "bundled scripts or references, path like scripts/run.py";
pub const SAVE_NEEDS: &str = "save_skill 需要 name、description、instructions";

/// What the model is told after the draft went to the user.
pub fn saved_draft(name: &str) -> String {
    format!(
        "已把技能「{name}」的草稿交給使用者確認；使用者按「存」之後才會存進技能庫，不要當作已經存好。"
    )
}

/// What the model is told when it looks back at a job the Bot just did (M4-29, FR-rule-15).
pub const LEARN_SYSTEM: &str = "你在幫一個會操作電腦、網頁和指令的 Bot 整理經驗。下面是它剛做完的一件事：使用者說的話、Bot 的回答、它依序用過的工具和結果，以及它已經會的技能。\n\
如果這是在某個網站或程式上動手、以後還會再做的事（註冊、下單、填表、匯出報表、改設定…），把這次成功的最短做法寫成一個技能；聊天、查資料、一次性的事就不用存。\n\
只回一個 JSON 物件，不要別的字：\n\
不用存：{\"skip\":true}\n\
要存：{\"name\":\"技能名稱\",\"description\":\"一句話\",\"instructions\":\"Markdown 本文\",\"why\":\"一句話：學到了什麼\"}\n\
· name：網站或程式加上那件事，例如「蝦皮 註冊」「Calc 加總一欄」；不能有 / 或換行。已經有做同一件事的技能，就用完全相同的名稱，把舊的做法和這次的合併成新的一版。\n\
· description：第一句先寫網站網域或程式名稱，再寫什麼時候用，例如「shopee.tw：在蝦皮註冊新帳號時用」。\n\
· instructions 固定兩段：「## 步驟」照順序寫，用畫面上看得到的名字（按鈕「註冊」、欄位「電子郵件」），不寫元件編號、座標、等待秒數；「## 陷阱」寫這次失敗或繞路的地方、使用者糾正過的地方，沒有就寫「（還沒有）」。\n\
· 每次不一樣的內容（帳號、文字、檔名、網址的變動部分）寫成 {{名稱}} 這種空格。密碼、驗證碼、卡號、個人資料一律不寫值。\n\
· Bot 記在記憶裡、之後可能被更正的事不抄進技能：人設和身分（誰、幾歲、有沒有小孩、懷孕幾週）、寫法和口吻、產品名稱和連結、價格、名單和日期。要用時寫「照記憶裡〔筆記標題〕」；抄進來的那份不會跟著更正，下次就會用舊的或別人的。\n\
· 用繁體中文。";

/// The input of [`LEARN_SYSTEM`]: what was said, the steps, the skills it knows and the ones near.
pub fn learn_input(talk: &str, steps: &str, known: &str, near: &str) -> String {
    let none = |s: &str| {
        if s.is_empty() {
            "（沒有）".to_owned()
        } else {
            s.to_owned()
        }
    };
    format!(
        "使用者和 Bot 說的話：\n{}\n\nBot 依序做的步驟：\n{}\n\nBot 已經會的技能：\n{}\n\n可能是同一件事的技能全文：\n{}",
        none(talk),
        none(steps),
        none(known),
        none(near)
    )
}

/// One step of [`learn_input`]: the tool, its arguments and how it ended.
pub fn learn_step(n: usize, name: &str, args: &str, outcome: &str, text: &str) -> String {
    match outcome {
        "done" => format!("{n}. {name} {args} → 成功"),
        _ => format!("{n}. {name} {args} → 沒成功（{outcome}）：{text}"),
    }
}

/// A line of what the person said, for [`learn_input`].
pub fn learn_user(text: &str) -> String {
    format!("使用者：{text}")
}

/// A line of what the Bot answered, for [`learn_input`].
pub fn learn_bot(text: &str) -> String {
    format!("Bot：{text}")
}

/// The full text of a skill near the job, for [`learn_input`].
pub fn learn_near(name: &str, md: &str) -> String {
    format!("### {name}\n{md}")
}

#[cfg(test)]
mod tests {
    use super::*;

    // M4-29.1
    #[test]
    fn the_look_back_input_says_none_for_empty_parts() {
        let t = learn_input("a", "", "", "");
        assert_eq!(t.matches("（沒有）").count(), 3);
        assert!(learn_step(2, "browser", "{}", "done", "").ends_with("成功"));
        assert!(learn_step(2, "browser", "{}", "failed", "壞了").contains("壞了"));
        assert!(not_found("x", &[]).contains("沒有"));
        assert!(learn_near("a", "b").starts_with("### a"));
    }
}
