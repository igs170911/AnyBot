//! What a conversation in a project folder (「寫程式」) tells the model: how to
//! work on code, and the project's own instructions.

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
- 回答要短：改了什麼（路徑:行號）、怎麼驗證的、還有什麼沒做。不畫圖表、不寫長報告。";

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
