//! Text the browser tools write for the model (not interface text, so it is
//! not translated through the catalog; `scripts/check-i18n.mjs` skips it).

pub fn blocked_metadata(url: &str) -> String {
    format!("擋下：{url} 是雲端中繼資料位址，一律不連")
}

pub fn blocked_port(url: &str) -> String {
    format!("擋下：{url} 用的是 Docker 的埠，一律不連")
}

pub fn blocked_scheme(url: &str) -> String {
    format!("擋下：{url} 不是網頁網址，不連")
}

pub const NAV_NO_CONTEXT: &str = "擋下：這次換網址不屬於任何一次工具呼叫";

pub fn blocked_by_gate(url: &str, why: &str) -> String {
    format!("沒有打開 {url}：{why}")
}

pub const FILLED: &str = " 值：（已填）";
pub const CHECKED: &str = " 已勾選";
pub const UNCHECKED: &str = " 未勾選";
pub const DISABLED: &str = " （停用）";
pub const NO_ELEMENTS: &str = "這一頁沒有可以操作的元素。";
pub const ELEMENTS_HEAD: &str = "可以操作的元素（用編號指定）：";
pub const NO_TABLES: &str = "這一頁沒有表格。";
pub const NOT_FOUND: &str = "頁面文字裡找不到這個字。";
pub const TEXT_CUT: &str = "…（頁面文字太長，後面的省略了）";

pub fn value_is(v: &str) -> String {
    format!(" 值：「{v}」")
}

pub fn options_are(list: &str) -> String {
    format!(" 選項：{list}")
}

/// The page's text goes on after `next` of `total` characters.
pub fn text_goes_on(next: u64, total: u64) -> String {
    format!("…（還沒完：到第 {next} 字，共 {total} 字；read 加 from={next} 讀下去）")
}

/// A table goes on after row `next` of `rows`.
pub fn rows_cut(next: u64, rows: u64) -> String {
    format!("…（還沒完：到第 {next} 列，最長的表格共 {rows} 列；read table 加 from={next} 讀下去）")
}

/// What `eval` gave was longer than what is handed over.
pub fn eval_cut(all: usize) -> String {
    format!("…（還沒完，共 {all} 字；用 slice 分段取）")
}

pub fn more_elements(n: u64) -> String {
    format!("…還有 {n} 個元素沒列出（用 scroll 往下再 read，或 read 的 find 找字）")
}

pub fn table_head(n: usize) -> String {
    format!("表格 {n}：")
}

pub fn page_head(url: &str, title: &str) -> String {
    format!("網址：{url}\n標題：{title}")
}

pub fn need(name: &str) -> String {
    format!("缺少參數 {name}")
}

pub fn bad_action(a: &str) -> String {
    format!("沒有「{a}」這個動作")
}

pub const BAD_URL: &str = "網址要是 http:// 或 https:// 開頭的完整網址";

pub fn opened(url: &str, title: &str) -> String {
    format!("已打開 {url}\n標題：{title}\n用 read 看內容。")
}

pub fn still_loading(secs: u64) -> String {
    format!("{secs} 秒內還沒載入完，先回報現在的狀態。")
}

pub fn tab_line(n: usize, current: bool, url: &str, title: &str) -> String {
    let mark = if current { "（目前）" } else { "" };
    format!("[{n}]{mark} {title} — {url}")
}

/// The page is in the person's own Chrome, not in a browser of the Bot's.
pub const IN_PERSONS: &str = "（這是使用者自己的 Chrome，用他的登入；你的視窗這一輪結束會關，要留給他看的頁面用 computer 的 open_app 加 keep:true 開。）";
pub const PERSON_CHROME_OFF: &str =
    "使用者的 Chrome 現在接不上（沒開著，或遠端偵錯關了），這次改用 computer 操作。";
pub const PERSON_CHROME_REFUSED: &str =
    "使用者沒有在 Chrome 按「允許」，沒有接上；不要一直重試，這次改用 computer 操作。";
pub const NO_TABS: &str = "這一輪還沒有開任何分頁。";
pub const NO_BACK: &str = "沒有上一頁可以回。";
pub const WAIT_STOPPED: &str = "等待被停止了";

pub fn waited_secs(s: f64) -> String {
    format!("等了 {s} 秒")
}

pub fn text_appeared(want: &str, secs: f64) -> String {
    format!("「{want}」出現了（{secs:.1} 秒）")
}

pub fn text_not_appeared(want: &str, secs: f64) -> String {
    format!("等了 {secs} 秒，「{want}」沒有出現")
}

pub fn now_at(url: &str) -> String {
    format!("網址變成：{url}")
}

pub fn title_now(t: &str) -> String {
    format!("標題變成：{t}")
}

pub fn new_text(t: &str) -> String {
    format!("新出現的文字：\n{t}")
}

pub const NO_CHANGE: &str = "頁面沒有明顯變化。";

pub fn dialog_opened(kind: &str, msg: &str) -> String {
    format!("頁面跳出了 {kind} 對話框：「{msg}」，用 dialog 處理")
}

pub const DIALOG_OPEN: &str = "頁面有對話框，用 dialog 處理";
pub const NO_TAB: &str = "還沒有開著的網頁，先用 open 打開一個網址";

pub fn no_such_tab(n: u64) -> String {
    format!("沒有第 {n} 個分頁，用 tabs 看現在有哪些")
}

pub fn no_such_profile(name: &str) -> String {
    format!("沒有叫「{name}」的設定檔指定給這個 Bot")
}

pub const NO_BROWSER: &str =
    "主機上找不到 Chrome 或 Chromium，沒辦法開瀏覽器；只是讀公開網頁的話，改用 web_fetch。";

pub const NO_BROWSER_SKIPPED: &str =
    "使用者選了先不下載瀏覽器，這次沒辦法開；只是讀公開網頁的話，改用 web_fetch。";

pub fn browser_download_failed(why: &dyn std::fmt::Display) -> String {
    format!("下載瀏覽器失敗：{why}；只是讀公開網頁的話，改用 web_fetch。")
}

pub const USERNS_BLOCKED: &str = "這台系統（Ubuntu 23.10 以上）不讓下載來的瀏覽器開沙盒，瀏覽器開不起來；AnyBot 不會關掉沙盒硬開。請告訴使用者：安裝系統的 Google Chrome 或 Chromium（裝好 AnyBot 會自動用它）。不要一直重試；只是讀公開網頁的話，改用 web_fetch。";

pub fn launch_failed(why: &str) -> String {
    format!("瀏覽器開不起來：{why}")
}

pub fn failed(why: &str) -> String {
    format!("瀏覽器出錯了：{why}")
}

pub const SHOT_NOTHING: &str = "截圖失敗：瀏覽器沒有回圖。";

pub fn shot_done(name: &str, w: u64, h: u64, boxes: bool) -> String {
    let b = if boxes {
        "，元素上畫了編號框"
    } else {
        ""
    };
    format!("已截圖 {name}（{w}×{h}{b}）")
}

pub const BROWSER_DESC: &str = "用程式操作 Chrome：網頁登入、填表、操作照編號用它（不猜座標），設定檔會保留登入。已接 MCP 的服務先用 mcp__ 工具。";

pub fn no_element(what: &str, by_id: bool) -> String {
    if by_id {
        format!("這一頁找不到 [{what}]，請重讀頁面")
    } else {
        format!("這一頁找不到文字是「{what}」的元素，請重讀頁面")
    }
}

pub const NOTE_READ: &str = "open 回文字與元素編號 [n]，後續以 id 操作並回報變化。";

pub const NOTE_REREAD: &str = "頁面變動後重新 read，不猜編號。";

pub const NOTE_FETCH: &str = "只讀公開網頁文字時優先用 web_fetch。";

pub const NOTE_LOGIN: &str = "登入先查 vault_list，有存就用 type+secret+field 填入。";
/// The browser's tab has no window of its own (headless on a Mac): only the card opens it for the person (#670).
pub const NOTE_HANDOFF: &str = "未存登入、驗證碼或 2FA 時呼叫 hand_over_computer（where 寫 browser，附 instruction 與 done_when），會替使用者開分頁並於完成後回新頁。";

#[cfg(test)]
mod tests;

pub const DIALOG_NONE: &str = "現在沒有對話框要處理";
pub const SELECT_ONLY: &str = "這個元素不是下拉選單，不能用 select";

pub fn not_editable(label: &str) -> String {
    format!("「{label}」不是可以輸入文字的欄位")
}

pub fn is_disabled(label: &str) -> String {
    format!("「{label}」是停用的，點不了")
}

pub fn no_option(want: &str, options: &str) -> String {
    format!("選單裡沒有「{want}」，有這些選項：{options}")
}

pub fn field_now(label: &str, value: &str) -> String {
    format!("欄位「{label}」現在是「{value}」")
}

pub fn selected(label: &str, chosen: &str) -> String {
    format!("「{label}」選了「{chosen}」")
}

pub fn scrolled(y: i64, max: i64) -> String {
    format!("捲動後位置 {y} / {max}")
}

pub fn bad_key(k: &str) -> String {
    format!(
        "不認得按鍵「{k}」；可以用 Enter、Tab、Escape、Backspace、Delete、方向鍵、Home、End、PageUp、PageDown、空白鍵、單一字元，或 ctrl+a 這類組合"
    )
}

pub fn dialog_answered(accept: bool) -> String {
    if accept {
        "已按確定".to_owned()
    } else {
        "已按取消".to_owned()
    }
}

pub const EVAL_WRITES: &str =
    "eval 只能讀頁面，這段腳本會改東西，沒有執行。要改頁面請用 click、type 這些動作。";
pub const EVAL_AFTER_SECRET: &str =
    "這個分頁填過秘密（帳密、卡片），之後不能再用 eval。要看頁面請用 read 或 screenshot。";
pub const NOT_FILE_INPUT: &str = "這個元素不是選檔案的欄位，不能用 upload";

pub fn no_such_file(path: &str) -> String {
    format!("找不到檔案 {path}")
}

pub fn uploaded(label: &str, name: &str) -> String {
    format!("已把 {name} 放進「{label}」")
}

pub const DOWNLOAD_NOTHING: &str = "沒有開始下載：要給 url，或指定會下載的連結（id 或 text）";

pub fn download_failed(why: &str) -> String {
    format!("下載沒有完成：{why}")
}

pub fn downloaded(path: &str, bytes: u64) -> String {
    format!("已下載到 {path}（{bytes} 位元組）")
}

pub fn eval_result(v: &str) -> String {
    format!("結果：{v}")
}

pub const FETCH_DESC: &str = "讀公開網頁文字（不連內部／本機）；需登入或互動改用 browser。";
pub const FETCH_ARG_URL: &str = "要讀的網址（沒寫 https:// 就當作 https）";
pub const FETCH_INTERNAL: &str = "這是本機或內部網路的位址，web_fetch 不讀";
pub const FETCH_TOO_MANY_REDIRECTS: &str = "轉址超過 10 次，停下來了";
pub const FETCH_TOO_SLOW: &str = "20 秒內沒讀完，停下來了";
pub const FETCH_NOT_TEXT: &str =
    "這不是文字內容（圖片、檔案等），web_fetch 讀不了；要存檔請用 browser 的 download";
pub const FETCH_BIG: &str = "…（網頁超過 3 MB，後面的沒讀）";

pub fn fetch_status(code: u16) -> String {
    format!("對方回了 {code}，沒有讀到內容")
}

pub fn fetch_failed(why: &str) -> String {
    format!("讀不到這個網址：{why}")
}

pub fn fetch_redirect_blocked(url: &str, why: &str) -> String {
    format!("轉址到 {url} 被擋下：{why}")
}

pub const NO_VAULT: &str = "這裡沒有秘密庫，不能填秘密";
pub const FILL_NEED_FIELD: &str = "要填哪一欄：field 要寫 username、password 或 otp（卡片：number、expiry、cvv、holder；聯絡資訊：name、phone、email、address）";
pub const FILL_NO_VALUE: &str = "這筆秘密沒有這一欄的值";
pub const FILL_URL_CHANGED: &str = "等待核准的時候分頁換了網址，已取消填入";
pub const FILL_CARD_HTTPS: &str = "卡片只填進 https 的網頁（本機 localhost 除外），這個網頁不是";
pub const FILL_NO_FIELD: &str = "頁面上找不到這一欄；可以先 read，再用 id 指定";

pub fn no_such_secret(id: i64) -> String {
    format!("沒有編號 {id} 的秘密；用 vault_list 看有哪些")
}

pub fn not_fillable(name: &str) -> String {
    format!("「{name}」不是登入資訊、卡片或聯絡資訊，不能填進網頁")
}

pub fn bad_fill_field(field: &str) -> String {
    format!("這種秘密沒有「{field}」這一欄")
}

pub fn fill_refused(why: &str) -> String {
    format!("沒有填入：{why}")
}

pub fn secret_filled(name: &str, field: &str, label: &str) -> String {
    format!("已把「{name}」的 {field} 填進「{label}」（值不顯示）")
}

pub fn already_replied(days: i64, url: &str) -> String {
    let when = if days <= 0 {
        "今天".to_owned()
    } else {
        format!("{days} 天前")
    };
    format!("沒有送出：這個帳號{when}回過這一篇（{url}）。同一篇不要再回，換下一篇。")
}

pub fn post_log_unreadable(why: &str) -> String {
    format!("沒有送出：發文紀錄讀不出來（{why}），沒辦法確定這一篇回過沒有")
}

pub fn check_refused(why: &str) -> String {
    format!("沒有送出：發布前檢查沒通過（{why}）。照理由改過再送，或不要送。")
}

pub const CHECK_NOT_SENT: &str =
    "沒有送出：發布前檢查沒辦法執行，使用者選了不要送出。不要再送一次。";

pub const CHECK_NO_CARD: &str = "沒有送出：發布前檢查沒辦法執行，又沒辦法問使用者，所以不送。";

pub const CHECK_SYSTEM: &str = "你是發文前的檢查員。使用者會給你一段 Bot 準備發出去的文字，和使用者訂的規則（可能沒有）。判斷這段文字能不能發。第一行只寫 PASS 或 FAIL；FAIL 的話，在同一行 FAIL 後面用一句話說理由。不要寫其他東西。";

pub const CHECK_EMPTY: &str = "檢查的模型沒有給答案";

pub const CHECK_NO_REASON: &str = "沒有說明理由";

pub fn check_unreadable(line: &str) -> String {
    let head: String = line.chars().take(40).collect();
    format!("檢查的答案看不懂（{head}）")
}

pub fn check_user(rules: &str, text: &str) -> String {
    let rules = rules.trim();
    let rules = if rules.is_empty() {
        "（沒有特別訂規則：看有沒有不當、洩漏隱私、明顯錯誤的地方）"
    } else {
        rules
    };
    format!("規則：\n{rules}\n\n要發的文字：\n{text}")
}

pub const NOT_SENT: &str =
    "沒有送出：字還留在輸入框裡，這一下沒有把它送出去。先看畫面確認，不要直接再送一次。";

pub fn sent_ok(post: &str, link: &str) -> String {
    if link.is_empty() {
        format!("已送出：{post}（頁面上看得到，沒找到它自己的網址）")
    } else {
        format!("已送出：{link}")
    }
}

pub const SENT_UNCONFIRMED: &str =
    "還沒確認：輸入框清空了，但頁面上還沒看到這段字。不要再送一次，先回原本那篇看看。";

pub fn post_log_failed(why: &str) -> String {
    format!("字已經送出了，但發文紀錄寫不進去（{why}）：同一篇之後可能被重複回覆，請告訴使用者")
}

pub fn ago(ms: i64) -> String {
    let mins = ms / 60_000;
    if mins < 60 {
        format!("{} 分鐘前", mins.max(1))
    } else if mins < 24 * 60 {
        format!("{} 小時前", mins / 60)
    } else {
        format!("{} 天前", mins / (24 * 60))
    }
}

pub fn no_posts(days: i64) -> String {
    format!("這個設定檔 {days} 天內沒有發文紀錄")
}

pub fn posts_head(n: usize, profile: &str) -> String {
    format!("設定檔「{profile}」最近的發文（{n} 筆，新的在前）：")
}

pub fn post_line(when: &str, post: &str, sent: &str) -> String {
    if sent.is_empty() {
        format!("- {when} 回覆 {post}")
    } else {
        format!("- {when} 回覆 {post} → {sent}")
    }
}

pub const SEARCH_DESC: &str =
    "網路搜尋（標題、網址、日期、摘要）；再以 web_fetch 讀選中結果，勿猜網址或重試失效連結。";
pub const SEARCH_ARG_QUERY: &str = "as typed into a search engine";
pub const SEARCH_ARG_COUNT: &str = "at most (default 8, max 10)";
pub const SEARCH_BROWSER: &str = "瀏覽器搜尋頁";
pub const SEARCH_NONE: &str = "沒有找到結果。換個關鍵字再試。";

/// Where the person sets the key: 管理 › 安全 › 網路搜尋 (the web page's `#/manage/security`).
pub const KEY_PLACE: &str = "[管理 › 安全 › 網路搜尋](#/manage/security)";

/// Said when a search ran without a key and came back empty or failed (#671).
pub fn ask_for_key() -> String {
    format!(
        "\n（這次沒有 Exa 金鑰，是用瀏覽器開搜尋頁，常被驗證碼擋住。請用白話告訴使用者：到 {KEY_PLACE} 貼上 Exa 金鑰，搜尋會穩很多；照抄這個連結，不要提工具或變數的名稱。）"
    )
}

pub fn search_exa_failed(why: &str) -> String {
    format!(
        "（Exa 搜尋失敗：{why}，改用瀏覽器搜尋頁；一直失敗的話，請使用者到 {KEY_PLACE} 檢查或換一把金鑰）\n"
    )
}

pub fn search_failed(why: &str) -> String {
    format!("搜尋失敗：{why}")
}

pub fn search_result(query: &str, source: &str, hits: &[crate::search::Hit]) -> String {
    if hits.is_empty() {
        return format!("搜尋「{query}」（{source}）：{SEARCH_NONE}");
    }
    let mut out = format!("搜尋「{query}」（{source}）找到 {} 筆：\n", hits.len());
    for (i, h) in hits.iter().enumerate() {
        out.push_str(&format!("\n{}. {}\n   {}\n", i + 1, h.title, h.url));
        if !h.date.is_empty() {
            out.push_str(&format!("   日期：{}\n", h.date));
        }
        if !h.snippet.is_empty() {
            let one_line = h.snippet.split_whitespace().collect::<Vec<_>>().join(" ");
            out.push_str(&format!("   {one_line}\n"));
        }
    }
    out
}

pub const FETCH_PICTURES: &str = "圖（有助理解才放，整行照抄）：";
pub const FETCH_VIA_BROWSER: &str = "（直接讀被擋或是空的，這是用 Bot 的瀏覽器讀到的）";

// The system browser (Safari, Firefox) as the fallback (#665).

pub const SAFARI_OFF: &str = "Safari 還沒允許遠端自動化，沒辦法開；請使用者在 Safari 的「設定 › 進階」勾選顯示開發者功能，再到「開發」選單勾選「允許遠端自動化」，或先用 web_fetch 讀公開網頁。";

pub const SAFARI_SKIPPED: &str =
    "使用者先不開 Safari 的遠端自動化，這次沒辦法開；只是讀公開網頁的話，改用 web_fetch。";

/// An action only a Chrome-family browser does; `offered` is whether the person was asked about downloading one.
pub fn needs_chrome(action: &str, offered: bool) -> String {
    let tail = if offered {
        "已經問過使用者要不要下載 Chromium；沒有下載，這個動作這次做不到。"
    } else {
        "只是讀公開網頁的話，改用 web_fetch；要做這個動作，請使用者裝一個 Chrome 類瀏覽器。"
    };
    format!("這個動作（{action}）要 Chrome 類瀏覽器，系統的 Safari／Firefox 做不到。{tail}")
}

pub const CHROME_READY: &str =
    "已下載 Chromium。請重新用 open 開網址再做這個動作（之前開的頁面沒有了）。";

pub const SEND_NEEDS_CHROME: &str =
    "發布前要檢查內容，這一步要 Chrome 類瀏覽器；系統的 Safari／Firefox 不送出。";

pub fn sys_scrolled(y: i64, max: i64) -> String {
    format!("已捲動，現在在 {y} 像素處（最多 {max}）")
}
