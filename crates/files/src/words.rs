//! Everything the file and command tools say to the model (descriptions and results).

use anybot_tools::Note;

pub const READ_FILE: &str = "讀文字檔（帶行號）。";
pub const READ_FILE_NOTES: &[Note] = &[
    Note::plain(
        "相對路徑以工作資料夾為準（~ 為家目錄）；最多 2000 行，可用 offset/limit 續讀，行號與 tab 非內容。",
    ),
    Note::with(
        &["edit_file"],
        "修改前先讀一次，edit_file 的 old_text 勿帶行號。",
    ),
    Note::with(&["list_dir"], "列目錄用 list_dir。"),
    Note::with(&["search"], "大檔先用 search 找行號再以 offset 讀。"),
];
pub const EDIT_FILE: &str = "替換文字檔中 old_text 為 new_text（old_text 留空則新建或整檔覆寫）。";
pub const EDIT_FILE_NOTES: &[Note] = &[
    Note::plain(
        "old_text 須唯一命中（否則多帶前後文或 replace_all: true）；自動保留 CRLF 並建父目錄。",
    ),
    Note::with(
        &["read_file"],
        "改前先 read_file，old_text 精準比對且不帶行號。",
    ),
    Note::plain("成功回傳改動前後幾行；需驗證時讀回或跑測試。"),
];
pub const LIST_DIR: &str = "列目錄內容（資料夾優先，最多 2000 項）。";
pub const LIST_DIR_NOTES: &[Note] = &[
    Note::plain("不給 path 則列工作資料夾。"),
    Note::with(&["search"], "跨檔找字用 search。"),
    Note::with(&["read_file"], "看檔用 read_file。"),
];
pub const SEARCH: &str =
    "以正則搜尋檔案文字，回「路徑:行號:內容」（略過 .gitignore/.git/二進位）。";
pub const SEARCH_NOTES: &[Note] = &[
    Note::plain("預設搜工作資料夾，可用 glob 過濾；最多 2000 行。"),
    Note::plain("正則特殊字元（. * + ? [ ] ( )）須跳脫。"),
    Note::with(&["read_file"], "命中後用 read_file+offset 讀完整段落。"),
];
#[cfg(not(windows))]
pub const SHELL: &str = "於工作資料夾執行 /bin/sh -c 指令（stdin 關閉）。";
#[cfg(windows)]
pub const SHELL: &str = "於工作資料夾執行 Windows PowerShell 指令（stdin 關閉）。";
#[cfg(not(windows))]
pub const SHELL_LINE: &str =
    "command line for /bin/sh -c; {{secret:name}} is filled in at run time";
#[cfg(windows)]
pub const SHELL_LINE: &str =
    "Windows PowerShell 5.1 command (no &&, use ;); {{secret:name}} is filled in at run time";
pub const SHELL_NOTES: &[Note] = &[
    Note::plain("timeout 預設 30 秒（上限 600），勿用 &；支援 {{secret:名}} 與 env 傳入指令密鑰。"),
    Note::with(
        &["terminal"],
        "逾時轉背景或設 interactive: true 開 PTY 後，用 terminal 編號操作。",
    ),
    Note::with(&["read_result"], "輸出過長遭截斷時用 read_result 讀。"),
    Note::with(
        &["read_file", "edit_file"],
        "讀寫檔優先用 read_file／edit_file。",
    ),
];
pub const TERMINAL: &str = "操作背景指令或 PTY（screen／type／key／stop／list）。";
pub const TERMINAL_NOTES: &[Note] = &[
    Note::plain("wait 等畫面穩定秒數（預設 4、上限 120）。"),
    Note::plain("用完的背景指令與伺服器要 stop。"),
    Note::with(
        &["shell"],
        "id 由 shell 提供；僅 interactive 終端機可 type／key。",
    ),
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
pub fn no_project(path: &str) -> String {
    format!("這段對話的專案資料夾不在了：{path}。請告訴使用者。")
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
/// The box a coding conversation's command runs in without being asked about.
pub const BOXED: &str = "這個指令沒有問使用者就跑，所以關在專案裡：只能寫這個專案，沒有網路，也開不了 port。如果是因為這樣失敗，用同一個指令再加 \"outside\": true 呼叫一次，會先問使用者；不要改別的寫法繞過去。";
pub const NO_BOX: &str = "這台現在沒辦法把指令關在專案裡，所以沒有執行。用同一個指令再加 \"outside\": true 呼叫一次，會先問使用者。";
/// macOS refused an Apple event (AppleScript error -1743): what the user has to switch on.
pub const AUTOMATION_DENIED: &str = "macOS blocked this: the user has not allowed AnyBot Hand to control that app. Ask them to open System Settings > Privacy & Security > Automation and turn it on for AnyBot Hand, then try again.";
/// A command tried to open a window inside the sandbox: point the model at the computer tool.
pub const NO_WINDOW: &str = "A desktop program cannot open a window from the shell (it runs in a sandbox with no display). To show an app or a file to the user, use the computer tool's open_app (pass the file path as `file` to open a file); use the shell only for commands without a window.";
pub fn moved_to_background(id: u32, secs: u64) -> String {
    format!(
        "已移到背景 #{id}（{secs} 秒還沒結束）。指令結束時系統會自動喚醒你繼續處理並回報；也可用 terminal 加編號 {id}（可帶 wait 等輸出或結束）查進度。目前的輸出："
    )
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
    format!(
        "終端機 #{id} 開著。用 terminal 加編號 {id} 看畫面、打字或按鍵（注意：互動終端機本身不會自己結束，長時任務若不需互動請改用一般 shell 執行，結束才會自動喚醒你；若留在互動終端機跑，請等到完成再結束回覆）。目前的畫面："
    )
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

pub const VAULT_LIST: &str =
    "列出使用者存好的登入帳號、卡片、聯絡資訊和指令密鑰（編號、名稱、網站、帳號、末四碼…）。";
pub const VAULT_LIST_NOTES: &[Note] = &[
    Note::plain("看不到密碼、完整卡號、安全碼、兩步驟驗證金鑰和密鑰的值。"),
    Note::with(
        &["shell"],
        "指令密鑰在 shell 的指令裡寫 {{secret:名稱}}，或放進 env。",
    ),
];
pub const VAULT_KIND: &str = "only this kind: login, card, contact or command_key";
pub const VAULT_QUERY: &str = "words in the name, site, account or hint";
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
    Note::plain("id 是結果上的「編號 #數字」；一次 20000 字，沒讀完照結尾的 offset 再叫一次。"),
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
