//! What a conversation in a project folder (「寫程式」) tells the model: how to
//! work on code, and the project's own instructions.

#[cfg(test)]
#[path = "code_words_tests.rs"]
mod tests;

/// Added instead of the note on what the screen can draw.
pub fn project_section(dir: &str, copy: &str, docs: &str) -> String {
    format!("{}{copy}\n\n{RULES}{docs}", place(dir))
}

fn place(dir: &str) -> String {
    format!("【專案】這段對話在 {dir} 寫程式。相對路徑從這裡算，指令也在這裡跑。")
}

/// Said when the folder is a copy of the project for this conversation alone.
pub fn own_copy(main: &str) -> String {
    format!(
        "\n這是專案的另一份（git worktree），有自己的分支，只給這段對話用。原本那份在 {main}，不要改那裡的檔案。\
git 沒有記錄的東西（安裝好的套件、.env）這裡沒有，需要時先安裝；缺設定檔就跟使用者說。"
    )
}

const RULES: &str = "【寫程式的規則】和前面的規則不一樣時照這裡。\n\
- 先讀懂再動手：找到相關的程式、呼叫它的地方和它的測試，照專案原本的寫法做。進子資料夾改東西前，先看那裡有沒有 AGENTS.md 或 CLAUDE.md。\n\
- 只改這件事需要的，不順手重排、改名或加功能。改檔案用 edit_file，不用指令改寫。\n\
- 使用者還沒提交的修改要留著。沒被要求就不 commit、不 push、不改 git 歷史。\n\
- 改完跑相關的測試、型別檢查或建置。失敗就讀錯誤再修；沒跑過或沒過就照實說，附上錯誤的那幾行。\n\
- 回答要短：改了什麼（路徑:行號）、怎麼驗證的、還有什麼沒做；術語和程式裡的名稱照用。不畫圖表、不寫長報告。";

/// One instruction file of the project.
pub fn doc(name: &str, text: &str) -> String {
    format!("\n\n【專案的說明：{name}】照著做；使用者在對話裡說的優先。\n{text}")
}

/// Said when the files are longer than what goes along.
pub fn cut(name: &str) -> String {
    format!("\n（{name} 太長，後面沒有放進來；需要時用 read_file 讀。）")
}

/// Said with the next message after the person put files of the project back.
pub fn rewound(files: &[&str], count: usize) -> String {
    let more = if count > files.len() { "…" } else { "" };
    format!(
        "（系統提醒：使用者把專案裡的 {count} 個檔案退回到以前的樣子：{}{more}。你之前對它們做的改動已經不在了，要用到時先重新讀。）",
        files.join("、")
    )
}

/// One checker's errors, the changed files' first.
pub fn type_errors_of(command: &str, here: &[String], elsewhere: &[String], more: usize) -> String {
    let list = |l: &[String]| l.iter().map(|e| format!("\n- {e}")).collect::<String>();
    let mut out = format!("`{command}`");
    if !here.is_empty() {
        out.push_str(&format!("\n你這次改的檔案：{}", list(here)));
    }
    if !elsewhere.is_empty() {
        out.push_str(&format!("\n其他檔案：{}", list(elsewhere)));
    }
    if more > 0 {
        out.push_str(&format!("\n還有 {more} 個沒列。"));
    }
    out
}

/// Said when the project's own checker finds errors after the Bot says it is done.
pub fn type_errors(found: &str) -> String {
    format!(
        "（系統提醒：你改完後自動檢查，專案有錯誤。{found}\n是你這次改動造成的就修好再回答，包括別的檔案用到你改的東西；原本就有、跟這次無關的不要動，在回答裡提一句。）"
    )
}

/// Said when the command the person set for the project fails after the Bot says it is done.
pub fn check_failed(command: &str, said: &str) -> String {
    format!(
        "（系統提醒：使用者要求這個專案每次改完都要通過 `{command}`，剛剛自動跑了，沒過：\n{said}\n找出原因修好再回答。跟你這次改動無關、本來就沒過的不要動；修不好就在回答裡照實說哪裡沒過。）"
    )
}

/// Said once when the Bot changed what a page looks like and never looked at the page.
pub fn look_at_page(files: &[String]) -> String {
    format!(
        "（系統提醒：你改了畫面的檔案（{}），還沒看過實際的樣子。用專案自己的開發指令把它開起來，用 browser 打開那一頁：看改的地方對不對、有沒有跑版或錯誤訊息，順手操作一次改到的功能。不對就修好再看一次，看完把你開的服務停掉。這次改動在畫面上看不出來，或開不起來，就直接回答，說明沒看過。）",
        files.join("、")
    )
}

/// Told at the start of `/review`, whose turn has none of the talk before it.
pub fn review(asked: &[String]) -> String {
    let asked = if asked.is_empty() {
        "（沒有更早的要求）".to_owned()
    } else {
        asked.join("\n")
    };
    format!(
        "【檢查改動】當成別人寫的程式來看，先前的討論不在這裡。使用者在這段對話要求過（舊的在前）：\n{asked}\n從 read_changes 開始。"
    )
}

/// Told during `/review` instead of running a call that acts.
pub fn review_refused(name: &str) -> String {
    format!(
        "沒有執行 {name}：/review 只看不改。用 read_changes、read_file、search 看，找到的錯用 mark_change 標出來；要修的使用者會再說。"
    )
}

/// What `ask_bot` is for in a project: a Bot may ask itself there.
pub const ASK_BOT_OR_HELPER: &str = "把一件事交給分身（bot 填「自己」）或另一個 Bot，等它做完，拿到它最後的回答。\
它看不到這段對話，要做什麼、已經知道什麼、要回報什麼都寫在 question。\n\
分身是你自己在同一個專案另開一段對話，讀過的東西不佔你的篇幅。要翻很多檔案才找得到的事、彼此無關可以同時做的事，就派分身，同一步可以一次派好幾個；一兩次搜尋就夠的事自己做。\
分身預設只查不改；要它動手就設 work，同時動手的分身不要派去改同一個檔案。分身說的重點自己再確認一次。\n\
別的 Bot 只在它比你更適合時才找。";
pub const ASK_BOT_OR_SELF: &str = "「自己」（分身），或要找的 Bot 的名字";
/// The word that stands for the Bot itself.
pub const SELF: &str = "自己";
pub const HELPER_WORK: &str = "只給分身：true 時它在專案的另一份動手改，做完改動自動放進你的專案（不會 commit）；預設 false 只查不改";

/// The name of a helper's conversation.
pub fn helper_title(line: &str) -> String {
    format!("分身：{line}")
}

/// What a helper is asked.
pub fn helper_asked(text: &str, work: bool) -> String {
    let how = if work {
        "專案是另開的一份，直接在這裡改，做完會自動放回去；不要 commit。改完要自己驗證過。最後回報：改了什麼、怎麼驗證的、沒做完的。"
    } else {
        "只能查，不能改檔案或跑指令。最後回報查到的結論，附路徑:行號；沒找到就說找過哪裡。"
    };
    format!(
        "{text}\n（你是分身：這是你在另一段對話裡交給自己的一部分工作，不是使用者直接問的，回答會交回那段對話。{how}）"
    )
}

/// Told to a helper that was only to find something out, instead of running the call.
pub fn look_refused(name: &str) -> String {
    format!(
        "沒有執行 {name}：你這次只查不改。用 read_file、list_dir、search 找答案；真的需要動手的，在回報裡說。"
    )
}

/// Told when there can be no copy of the project for a helper to work in.
pub fn helper_no_copy(why: &str) -> String {
    format!(
        "開不了專案的另一份給分身改（要是有 commit 的 git 專案）：{why}\n分身還是可以只查不改；要改的自己來。"
    )
}

/// Added to a helper's answer when its changes are in the project.
pub fn helper_brought(files: &[String]) -> String {
    const NAMED: usize = 30;
    if files.is_empty() {
        return "\n\n（分身沒有改到檔案。）".to_owned();
    }
    let more = if files.len() > NAMED { "…" } else { "" };
    let some = files[..files.len().min(NAMED)].join("、");
    format!(
        "\n\n（分身改的 {} 個檔案已經放進你的專案，沒有 commit：{some}{more}）",
        files.len()
    )
}

/// Added when the project changed under a helper so that its changes do not fit.
pub fn helper_clash(at: &str, why: &str) -> String {
    format!(
        "\n\n（分身的改動沒有放進你的專案，一個檔案都沒動：同樣的地方這段時間也改過。它那份在 {at}，讀那裡的檔案，自己把需要的改過來。{why}）"
    )
}

/// Added when a helper did not finish what it was to change.
pub fn helper_left(at: &str) -> String {
    format!("\n\n（分身沒做完，它的改動沒有放進你的專案，留在 {at}。）")
}

/// How a conversation in a project is summed up: the next step is done from this alone.
pub const SUMMARY_SYSTEM: &str = "【摘要】下面是在一個專案裡寫程式的對話。整理成交接，讓接手的人不用重讀就能接著做。用繁體中文，最長 4000 token，只用這個固定格式：\n\
使用者要的（附上原話，有改過就寫最後的）：\n\
要守的規矩和決定（使用者說的、專案的寫法，連原因）：\n\
讀過的程式和弄懂的事（路徑:行號，它做什麼、誰用到它）：\n\
改過的檔案（每個一行：路徑、改了什麼、為什麼）：\n\
跑過的檢查（指令照抄、結果；沒過的附上錯誤的那幾行）：\n\
試過不行的做法和原因：\n\
現在做到哪：\n\
下一步：\n\
還沒做完、還沒驗證的：\n\
路徑、函式名、指令、錯誤訊息照抄，不要改寫或憑印象補；只看過沒確認的寫「沒確認」。\
對話開頭如果已經有一份較早的摘要，它是權威：裡面的內容都要保留、合併進來，除非後面的對話明確推翻。\
每一項都要寫，沒有就寫「沒有」。不要加其他說明。";
