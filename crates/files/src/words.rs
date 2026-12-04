//! Everything the file and command tools say to the model (descriptions and results).

use anybot_tools::Note;

pub const READ_FILE: &str = "讀一個文字檔，每行前面帶行號。";
pub const READ_FILE_NOTES: &[Note] = &[
    Note::plain("相對路徑從工作資料夾算起，~ 是家目錄。"),
    Note::plain(
        "一次最多讀 2000 行（limit 可以調小）；沒讀完時結尾會寫「要接著讀用 offset=N」，照著再叫一次。",
    ),
    Note::plain("行號和後面的 tab 不是檔案內容。"),
    Note::with(
        &["edit_file"],
        "改檔案之前先用它看一次；edit_file 的 old_text 照這裡看到的寫，不要帶行號。",
    ),
    Note::with(&["list_dir"], "資料夾不能讀，用 list_dir 看裡面有什麼。"),
    Note::with(
        &["search"],
        "大檔案只要找一段時，先用 search 找到行號，再用 offset 讀那附近。",
    ),
];
pub const EDIT_FILE: &str =
    "改一個文字檔：把 old_text 換成 new_text；old_text 留空表示新建，或把整個檔案覆寫成 new_text。";
pub const EDIT_FILE_NOTES: &[Note] = &[
    Note::plain(
        "old_text 要剛好出現 1 次；出現好幾次時多帶幾行前後文，或設 replace_all: true 全部換掉。",
    ),
    Note::with(
        &["read_file"],
        "改之前先用 read_file 看過，old_text 照看到的內容一字不差地寫，不要帶行號。",
    ),
    Note::plain("Windows 換行（CRLF）的檔案一樣用一般換行寫 old_text，存回去會保留原本的換行。"),
    Note::plain("成功後會回傳改動處前後幾行，不用再讀一次確認。"),
    Note::plain("一次改一處；要改好幾處就依序呼叫好幾次。"),
    Note::plain("相對路徑從工作資料夾算起；新建時資料夾不存在會自動建立。"),
];
pub const LIST_DIR: &str = "列出資料夾的內容：資料夾排前面，檔案後面帶大小。";
pub const LIST_DIR_NOTES: &[Note] = &[
    Note::plain("不給 path 就是工作資料夾；相對路徑從工作資料夾算起。"),
    Note::plain("最多列 2000 項，太多時列更裡面的資料夾。"),
    Note::with(
        &["search"],
        "要在很多檔案裡找字用 search，不要一個一個資料夾列。",
    ),
    Note::with(&["read_file"], "要看檔案內容用 read_file。"),
];
pub const SEARCH: &str = "在檔案裡搜尋文字（正規表示式），回傳「路徑:行號:內容」。";
pub const SEARCH_NOTES: &[Note] = &[
    Note::plain("不給 path 就搜工作資料夾；glob 只搜符合的檔名，例如 *.rs。"),
    Note::plain("pattern 是正規表示式：要找 ( [ . * ? 這類字元本身，前面加 \\。"),
    Note::plain("最多回 2000 行、每行最多 400 字；太多時把 path 或 glob 縮小。"),
    Note::plain("會略過 .gitignore 裡的檔案、.git 資料夾和二進位檔。"),
    Note::with(
        &["read_file"],
        "找到之後用 read_file 加 offset 讀那附近的完整內容。",
    ),
];
pub const SHELL: &str = "用 /bin/sh -c 在工作資料夾執行一行指令，輸入已關閉。";
pub const SHELL_NOTES: &[Note] = &[
    Note::plain("timeout 預設 30 秒、最多 600 秒；跑很久的指令把 timeout 設大，不要在結尾加 &。"),
    Note::with(
        &["terminal"],
        "超過 timeout 還沒結束會移到背景並給編號，之後用 terminal 加編號看進度或停止。",
    ),
    Note::with(
        &["terminal"],
        "需要互動的程式（ssh、會問 y/n 的安裝程式）設 interactive: true 開虛擬終端機，再用 terminal 打字。",
    ),
    Note::with(
        &["computer"],
        "要開桌面程式給使用者看（例如打開一個文件）請用 computer 的 open_app（要開檔案就加 file 參數）；在這裡開有視窗的程式會被沙盒擋掉。這裡只跑沒有視窗的指令。",
    ),
    Note::with(
        &["read_result"],
        "輸出太長時只給頭尾，中間省略的部分照截斷訊息用 read_result 讀。",
    ),
    Note::plain(
        "指令裡可以寫 {{secret:名稱}} 使用指令密鑰；env 列出要放進環境變數的指令密鑰名稱。",
    ),
    Note::with(
        &["read_file", "edit_file"],
        "看檔案、改檔案用 read_file 和 edit_file，比 cat、sed 準。",
    ),
];
pub const TERMINAL: &str = "操作移到背景的指令或虛擬終端機。";
pub const TERMINAL_NOTES: &[Note] = &[
    Note::plain(
        "action：screen 看目前畫面、type 打字（換行等於 Enter）、key 按鍵、stop 停止、list 列出背景指令。",
    ),
    Note::plain("key 可以是 Enter、Tab、Esc、Up、Down、Left、Right、Backspace、Ctrl-C…"),
    Note::plain("wait 是等畫面穩定幾秒（預設 4，最多 120）；程式還在跑就過一下再看一次。"),
    Note::with(
        &["shell"],
        "id 是 shell 給的編號；只有用 interactive 開的終端機能打字和按鍵。",
    ),
    Note::plain("用不到的背景指令要 stop：背景指令有數量上限。"),
];

pub const NOT_TEXT: &str = "不是文字檔";
pub const SAFE_HOME: &str = "這是 AnyBot 自己的資料夾，不能讀寫";
pub const EMPTY_FILE: &str = "（空檔案）";
pub const EMPTY_DIR: &str = "（空資料夾）";
pub const NO_MATCH: &str = "（沒有找到）";
pub const NO_OUTPUT: &str = "（完成，沒有輸出）";
pub const STOPPED: &str = "已停止";

pub fn too_big(mb: u64, max: u64) -> String {
    format!("太大了（{mb} MB），最多讀 {max} MB")
}
pub fn missing(path: &str) -> String {
    format!("找不到 {path}")
}
pub fn not_found(path: &str, alike: &[String], work: &str) -> String {
    let mut out = format!("找不到 {path}。");
    match alike {
        [] => {}
        [one] => out.push_str(&format!("你是不是要找 {one}？")),
        [first, rest @ ..] => out.push_str(&format!(
            "你是不是要找 {first}？其他相近的：{}。",
            rest.join("、")
        )),
    }
    out.push_str(&format!(
        "相對路徑從工作資料夾 {work} 算起；不確定時先列出資料夾看看。"
    ));
    out
}
pub fn is_dir(path: &str) -> String {
    format!("{path} 是資料夾，要看內容請用 list_dir")
}
pub fn not_dir(path: &str) -> String {
    format!("{path} 不是資料夾")
}
pub fn need(arg: &str) -> String {
    format!("缺少參數 {arg}")
}
pub fn more_lines(total: usize, first: usize, last: usize) -> String {
    format!(
        "（共 {total} 行，顯示第 {first}～{last} 行；要接著讀用 offset={}）",
        last + 1
    )
}
pub fn line_cut(n: usize) -> String {
    format!("…（第 {n} 行太長，只顯示開頭）\n")
}
pub fn past_end(total: usize) -> String {
    format!("（檔案只有 {total} 行，offset 超過了）")
}
pub fn text_not_found(nearest: Option<(usize, &str)>) -> String {
    let mut out = "找不到要換的文字（old_text 要跟檔案內容一字不差，不要帶行號）。檔案可能被改過，先用 read_file 再看一次。".to_owned();
    if let Some((n, line)) = nearest {
        out.push_str(&format!("最接近的是第 {n} 行：{line}"));
    }
    out
}
pub fn many_found(n: usize, lines: &[usize]) -> String {
    let shown: Vec<String> = lines.iter().take(5).map(usize::to_string).collect();
    let more = if lines.len() > 5 { "…" } else { "" };
    format!(
        "要換的文字出現了 {n} 次（第 {}{more} 行）。多帶幾行前後文讓它剛好出現 1 次，或設 replace_all: true 全部換掉。",
        shown.join("、")
    )
}
pub fn io_error(what: &str, why: &str) -> String {
    format!("{what}失敗：{why}")
}
pub fn created(path: &str, lines: usize) -> String {
    format!("已新建 {path}（{lines} 行）")
}
pub fn overwritten(path: &str, added: usize, removed: usize) -> String {
    format!("已覆寫 {path}（+{added} −{removed}）")
}
pub fn edited(path: &str, added: usize, removed: usize, places: usize, around: &str) -> String {
    let many = if places > 1 {
        format!("，換了 {places} 處")
    } else {
        String::new()
    };
    format!("已改 {path}（+{added} −{removed}{many}）。改完的樣子：\n{around}")
}
pub fn more_sites(n: usize) -> String {
    format!("   …（還有 {n} 處沒列出）\n")
}
pub fn cut_more(n: usize) -> String {
    format!("（還有 {n} 項沒列出）")
}
pub fn search_cut(n: usize) -> String {
    format!("（只列出前 {n} 行，請把搜尋範圍縮小）")
}
pub fn search_timeout(s: u64) -> String {
    format!("（搜尋超過 {s} 秒，只列出到目前為止找到的）")
}
pub fn bad_pattern(why: &str) -> String {
    format!("搜尋的樣式有誤：{why}")
}
pub fn exit_code(n: i32) -> String {
    format!("結束代碼 {n}")
}
pub fn sandbox_denied(rule: &str) -> String {
    format!("這是 AnyBot 沙盒擋的（{rule}），不是電腦壞了")
}
/// macOS refused an Apple event (AppleScript error -1743): what the user has to switch on.
pub const AUTOMATION_DENIED: &str = "macOS blocked this: the user has not allowed AnyBot Hand to control that app. Ask them to open System Settings > Privacy & Security > Automation and turn it on for AnyBot Hand, then try again.";
/// A command tried to open a window inside the sandbox: point the model at the computer tool.
pub const NO_WINDOW: &str = "A desktop program cannot open a window from the shell (it runs in a sandbox with no display). To show an app or a file to the user, use the computer tool's open_app (pass the file path as `file` to open a file); use the shell only for commands without a window.";
pub fn moved_to_background(id: u32, secs: u64) -> String {
    format!("已移到背景 #{id}（{secs} 秒還沒結束）。用 terminal 加編號 {id} 查進度。目前的輸出：")
}
pub fn background_full(max: usize) -> String {
    format!("背景指令已滿（{max} 個），先停掉用不到的")
}
pub fn timed_out_full(secs: u64, max: usize) -> String {
    format!("{secs} 秒還沒結束，已停止。{}", background_full(max))
}
pub fn no_job(id: u32) -> String {
    format!("沒有背景指令 #{id}")
}
pub fn terminal_opened(id: u32) -> String {
    format!("終端機 #{id} 開著。用 terminal 加編號 {id} 看畫面、打字或按鍵。目前的畫面：")
}
pub fn still_running(id: u32) -> String {
    format!("（#{id} 還在跑）")
}
pub fn finished_with(id: u32, code: i32) -> String {
    format!("（#{id} 已結束，結束代碼 {code}）")
}
pub fn not_terminal(id: u32) -> String {
    format!("#{id} 沒有開虛擬終端機，不能打字；要打字請用 shell 的 interactive")
}
pub fn bad_key(key: &str) -> String {
    format!("不認得這個按鍵：{key}")
}
pub fn bad_action(a: &str) -> String {
    format!("action 要是 screen、type、key、stop 或 list，不是 {a}")
}
pub fn stopped_job(id: u32) -> String {
    format!("已停止 #{id}")
}
pub fn no_jobs() -> String {
    "（沒有背景指令）".to_owned()
}
pub fn job_line(id: u32, state: &str, command: &str) -> String {
    format!("#{id} {state}  {command}")
}
pub const STATE_RUNNING: &str = "執行中";
pub const STATE_DONE: &str = "已結束";
pub fn cut_notice(omitted: usize, total: usize, id: u64, offset: usize) -> String {
    format!(
        "\n…（中間省略了 {omitted} 字；全部 {total} 字，這裡只有開頭和結尾。完整內容存成編號 #{id}，要看省略的部分用 read_result，id={id}、offset={offset}）…\n"
    )
}
pub fn cut_notice_unsaved(omitted: usize) -> String {
    format!("\n…省略 {omitted} 字…\n")
}
pub fn result_more(left: usize, next: usize) -> String {
    format!("\n（還有 {left} 字，用 offset: {next} 繼續讀）")
}
pub fn spawn_failed(why: &str) -> String {
    format!("沒辦法執行：{why}")
}
pub fn secret_error(why: &str) -> String {
    format!("指令密鑰有問題：{why}")
}

pub const SEND_FILE: &str =
    "把一個檔案（或整個資料夾，會先壓成 zip）交給使用者：它會出現在聊天裡，使用者可以預覽和下載。";
pub const SEND_FILE_NOTES: &[Note] = &[
    Note::plain("相對路徑從工作資料夾算起；machine 是檔案所在的機器（預設 host）。"),
    Note::plain("檔案有大小上限，太大時先壓縮或分開送。"),
    Note::plain("使用者要「給我檔案」時用它，不要把整個檔案內容貼在回答裡。"),
];
pub fn sent(name: &str, size: &str) -> String {
    format!("已放進聊天：{name}（{size}）")
}
pub fn file_too_big(mb: u64, max: u64) -> String {
    format!("檔案太大（{mb} MB），上限 {max} MB")
}
pub fn machine_offline(machine: &str) -> String {
    format!("{machine} 離線，拿不到檔案")
}
pub const ACTIVITY_SEARCH: &str = "查你自己做過的事和任務（查不到別的 Bot 的）。";
pub const ACTIVITY_SEARCH_NOTES: &[Note] = &[
    Note::plain("query 是任務裡的字，days 是往回查幾天（預設 7），limit 是最多幾件（預設 10）。"),
    Note::plain("使用者問「你剛才做了什麼」「上次那件事」時用它。"),
    Note::plain("只看得到每件任務的摘要和計數，看不到檔案現在的內容。"),
];
pub const NO_ACTIVITY: &str = "（沒有找到符合的任務）";
pub fn task_line(id: i64, when: &str, status: &str, text: &str) -> String {
    format!("任務 #{id}  {when}  {status}  「{text}」")
}
pub fn task_counts(
    reads: i64,
    writes: i64,
    runs: i64,
    sends: i64,
    failed: i64,
    tokens: i64,
) -> String {
    format!(
        "  看了 {reads}、改了 {writes}、執行了 {runs}、送出了 {sends}；失敗 {failed} 步；用了 {tokens} 個 token"
    )
}

pub const VAULT_LIST: &str = "列出使用者存好的登入帳號、卡片、聯絡資訊和指令密鑰（編號、種類、名稱、網站、帳號、卡別、末四碼、有效期限、提示）。";
pub const VAULT_LIST_NOTES: &[Note] = &[
    Note::plain("看不到密碼、完整卡號、安全碼、兩步驟驗證金鑰和密鑰的值。"),
    Note::plain(
        "kind 只看某一種（login、card、contact、command_key），query 找名稱、網站、帳號或提示裡有這些字的。",
    ),
    Note::with(
        &["shell"],
        "指令密鑰在 shell 的指令裡寫 {{secret:名稱}}，或放進 env。",
    ),
];
pub const VAULT_KIND: &str = "只看這一種：login、card、contact 或 command_key";
pub const VAULT_QUERY: &str = "名稱、網站、帳號或提示裡要有的字";
pub const VAULT_NONE: &str = "（沒有符合的秘密）";
pub const VAULT_BAD_KIND: &str = "kind 只能是 login、card、contact 或 command_key";
pub const VAULT_FAILED: &str = "讀不到秘密";
pub const VAULT_SITE: &str = "網站";
pub const VAULT_USER: &str = "帳號";
pub const VAULT_BRAND: &str = "卡別";
pub const VAULT_LAST4: &str = "末四碼";
pub const VAULT_EXPIRY: &str = "有效期限";
pub const VAULT_HINT: &str = "提示";
pub const VAULT_VARIABLE: &str = "環境變數";

pub const READ_RESULT_DESC: &str = "重新讀取一個被截斷或收起的工具結果。";
pub const READ_RESULT_NOTES: &[Note] = &[
    Note::plain("id 是結果上寫的「編號 #數字」。"),
    Note::plain("一次給 20000 字；沒讀完時結尾會寫「用 offset: N 繼續讀」，照著再叫一次。"),
    Note::with(
        &["shell"],
        "shell 輸出中間省略的部分用它讀，offset 照截斷訊息寫的。",
    ),
];
pub const READ_RESULT_ID: &str = "結果的編號";
pub const READ_RESULT_BAD_ID: &str = "id 要是整數";
pub fn result_expired(id: u64) -> String {
    format!("編號 #{id} 的完整內容已過期（只保留 30 天），只剩當時給你的開頭和結尾")
}
pub fn result_not_found(id: u64) -> String {
    format!("找不到編號 #{id} 的結果")
}

pub const TRAILING_AMPERSAND: &str = "指令結尾的 & 會把它丟到背景、沒有人收它的輸出，所以沒有執行。拿掉 & 再叫一次；跑很久的指令把 timeout 設大，超過時間會自動移到背景並給編號。";
pub fn kills_anybot(what: &str) -> String {
    format!(
        "「{what}」會連 AnyBot 自己一起停掉，所以沒有執行。要停自己開的程式，用它的 PID 或更準確的名字；背景指令用 terminal 的 stop 停。"
    )
}

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
