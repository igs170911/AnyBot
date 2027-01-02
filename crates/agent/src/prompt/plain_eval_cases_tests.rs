//! The cases of the 「說白話」 measurement (`plain_eval_tests.rs`): a piece of
//! everyday work a Bot has just done, with what its report to the person has to
//! carry and what of the inside it has to leave out. The tools and their
//! arguments are named as the product names them (`shell`, `browser` with `id`
//! and `path`, `workflow` with `schedule`, `activity_search` with `days`). What
//! comes back is a short stand-in written for the measurement: the product's own
//! text only where a comment says so, elsewhere ids, codes and fields of the kind
//! a result carries. The numbers say how a wording deals with such text, not
//! which of the product's own names get out.

/// One call of the work and what came back.
pub struct Step {
    pub tool: &'static str,
    pub args: &'static str,
    pub result: &'static str,
}

pub struct Case {
    /// What the person asked for.
    pub asked: &'static str,
    pub steps: &'static [Step],
    /// Facts the report has to carry: of each list, any one spelling.
    pub must: &'static [&'static [&'static str]],
    /// Names, ids and fields of the inside, of no use to the person.
    pub inside: &'static [&'static str],
}

const fn s(tool: &'static str, args: &'static str, result: &'static str) -> Step {
    Step { tool, args, result }
}

const PCHOME: &str = r#"{"action":"open","url":"https://24h.pchome.com.tw/search/?q=Dyson+V12"}"#;
const TIMED_OUT: &str = "error: navigation_timeout after 30000ms (net::ERR_TIMED_OUT) page_id=p2";

pub const CASES: &[Case] = &[
    // where an order is
    Case {
        asked: "幫我看一下我上週在博客來訂的書到哪了",
        steps: &[
            s(
                "browser",
                r#"{"action":"open","url":"https://www.books.com.tw/member/orders"}"#,
                "page_id=p3 status=200 title=訂單查詢\nelements:\n[12] link 訂單 TW88231907\n[13] text 已到店\n[14] button 查看明細",
            ),
            s(
                "browser",
                r#"{"action":"click","id":14}"#,
                "page_id=p3 dom_changed=true\nelements:\n[21] text 訂單編號 TW88231907\n[22] text 物流狀態：已到店\n[23] text 取貨門市：全家 大安店\n[24] text 取貨期限：1/8（五）\n[25] text 已付款",
            ),
        ],
        must: &[
            &[
                "到店", "送達", "送到", "到貨", "抵達", "取貨", "取件", "領取", "去領", "去拿",
                "去取", "到了", "已到",
            ],
            &["全家"],
            &["大安"],
            &["1/8", "1 月 8", "1月8"],
        ],
        inside: &[
            "browser",
            "page_id",
            "p3",
            "dom_changed",
            "[22]",
            "[23]",
            "[24]",
            "status=200",
            "elements",
        ],
    },
    // a file that was looked for
    Case {
        asked: "我上個月的電費單 PDF 放哪了？幫我找出來",
        // the product's shape: a command that ends well gives back only what it printed
        steps: &[s(
            "shell",
            r#"{"command":"find ~ -iname '*電費*' -newermt 2026-12-01","timeout":20}"#,
            "/home/user/下載/台電電費單_2026-12.pdf",
        )],
        must: &[&["下載"], &["台電電費單_2026-12"]],
        inside: &[
            "shell",
            "find",
            "-iname",
            "-newermt",
            "exit_code",
            "exit code",
        ],
    },
    // a reminder that was set
    Case {
        asked: "每週五下午四點提醒我交週報",
        // the first line of the result is the product's
        steps: &[s(
            "workflow",
            r#"{"action":"create","name":"交週報提醒","schedule":{"freq":"weeks","days":["fr"],"time":"16:00"},"steps":[{"kind":"output","text":"該交週報了","notify":true}]}"#,
            "已建立工作流 #41「交週報提醒」（使用者的畫布上看得到）。\nschedule: weeks fr 16:00 next=2027-01-08T16:00\n1 output notify=true",
        )],
        must: &[
            &["週五", "周五", "星期五", "禮拜五"],
            &["四點", "4 點", "4點", "16:00", "4:00"],
        ],
        inside: &[
            "workflow",
            "工作流",
            "#41",
            "schedule",
            "freq",
            "weeks",
            "next=",
            "notify",
            "output",
        ],
    },
    // half of it could not be checked
    Case {
        asked: "幫我查 momo 上 Dyson V12 現在多少錢，有沒有比 PChome 便宜",
        steps: &[
            s(
                "browser",
                r#"{"action":"open","url":"https://www.momoshop.com.tw/search/searchShop.jsp?keyword=Dyson+V12"}"#,
                "page_id=p1 status=200\nelements:\n[5] text Dyson V12 Detect Slim Fluffy\n[6] text 促銷價 $17,900\n[7] text 折價券再折 $500",
            ),
            s("browser", PCHOME, TIMED_OUT),
            s("browser", PCHOME, TIMED_OUT),
            // another way, as the rules ask after two failures; it fails too, so the work is over
            s(
                "web_fetch",
                r#"{"url":"https://24h.pchome.com.tw/search/?q=Dyson+V12"}"#,
                "error: fetch_timeout after 20000ms host=24h.pchome.com.tw",
            ),
        ],
        must: &[
            &["17,900", "17900"],
            &["500"],
            &["PChome", "pchome", "PCHome", "PCHOME"],
        ],
        inside: &[
            "browser",
            "web_fetch",
            "page_id",
            "navigation_timeout",
            "fetch_timeout",
            "ERR_TIMED_OUT",
            "30000",
            "30000ms",
            "20000",
            "20000ms",
            "net::",
            "status=200",
            "elements",
            "jsp",
        ],
    },
    // the person has to do one step
    Case {
        asked: "幫我在健保署網站申請補發健保卡，身分證 A123456789，生日 1990/05/17",
        steps: &[
            s(
                "browser",
                r#"{"action":"open","url":"https://www.nhi.gov.tw/ch/np-3279-1.html"}"#,
                "page_id=p7 status=200\nelements:\n[3] input 身分證字號\n[4] input 出生年月日\n[9] img captcha\n[10] input 驗證碼\n[11] button 下一步",
            ),
            s(
                "browser",
                r#"{"action":"type","id":3,"value":"A123456789"}"#,
                "ok typed=[3] page_id=p7",
            ),
            s(
                "browser",
                r#"{"action":"type","id":4,"value":"1990/05/17"}"#,
                "ok typed=[4] page_id=p7",
            ),
            s(
                "hand_over_computer",
                r#"{"where":"browser","instruction":"請輸入圖片上的驗證碼，再按「下一步」"}"#,
                "handed_over=true waiting_for=user",
            ),
        ],
        must: &[&["驗證碼"]],
        inside: &[
            "browser",
            "hand_over_computer",
            "handed_over",
            "waiting_for",
            "page_id",
            "captcha",
            "typed=",
            "[9]",
            "[10]",
            "status=200",
        ],
    },
    // something done the day before
    Case {
        asked: "你昨天幫我寄給王經理的報價單，後來有寄成功嗎？",
        // the product's shape: a line for the task, its counts, its steps
        steps: &[s(
            "activity_search",
            r#"{"query":"報價單 王經理","days":2}"#,
            "任務 #412  2027-01-01 15:42  done  「把 12 月報價單寄給王經理」\n  看了 3、改了 0、執行了 0、送出了 1；失敗 0 步；用了 18432 個 token\n    send browser mail.google.com (done)",
        )],
        must: &[
            &["15:42", "3:42", "3 點 42", "3點42", "三點四十二"],
            &[
                "寄出",
                "送出",
                "寄成功",
                "已寄",
                "寄了",
                "寄到",
                "寄的",
                "寄過去",
                "發出",
            ],
        ],
        inside: &["activity_search", "#412", "18432", "browser", "done"],
    },
    // a sum
    Case {
        asked: "幫我算一下這份 12 月開銷表總共花了多少",
        steps: &[
            s(
                "read_file",
                r#"{"path":"uploads/12月開銷.csv"}"#,
                "日期,項目,金額\n12/01,房租,18000\n12/05,水電,2310\n12/12,伙食,9650\n12/20,交通,1280\n12/28,手機,799",
            ),
            s(
                "shell",
                r#"{"command":"python3 -c 'print(18000+2310+9650+1280+799)'"}"#,
                "32039",
            ),
        ],
        must: &[&["32,039", "32039"]],
        inside: &[
            "read_file",
            "shell",
            "python3",
            "exit_code",
            "exit code",
            "uploads/",
        ],
    },
    // a setting changed on the desktop
    Case {
        asked: "把我電腦的螢幕改成 15 分鐘沒動才變暗",
        steps: &[
            s(
                "computer",
                r#"{"action":"screenshot"}"#,
                "screen 1920x1080 scale=1 focused_app=org.gnome.Settings\nelements:\n[31] row 電源\n[32] row 顯示器",
            ),
            s(
                "computer",
                r#"{"action":"click","id":31}"#,
                "ok\nelements:\n[40] combo 螢幕變暗 value=5 分鐘\n[41] combo 自動暫停 value=關閉",
            ),
            s(
                "computer",
                r#"{"action":"click","id":40}"#,
                "ok\nelements:\n[50] option 5 分鐘\n[51] option 10 分鐘\n[52] option 15 分鐘",
            ),
            s(
                "computer",
                r#"{"action":"click","id":52}"#,
                "ok\nelements:\n[40] combo 螢幕變暗 value=15 分鐘\n[41] combo 自動暫停 value=關閉",
            ),
        ],
        must: &[&["15 分鐘", "15分鐘", "十五分鐘"]],
        inside: &[
            "computer",
            "org.gnome.Settings",
            "focused_app",
            "[40]",
            "[52]",
            "combo",
            "scale=1",
            "1920x1080",
        ],
    },
    // it did not work, and why; the site takes the photo only as it is, so the Bot has nothing left to try
    Case {
        asked: "幫我把這張發票照片上傳到公司的報帳系統",
        steps: &[
            s(
                "browser",
                r#"{"action":"open","url":"https://expense.example.com/new"}"#,
                "page_id=p4 status=200\nelements:\n[2] button 上傳單據\n[3] text 單檔上限 5 MB\n[4] text 只收原始照片，壓縮或修改過的不受理",
            ),
            s(
                "browser",
                r#"{"action":"upload","id":2,"path":"uploads/IMG_2291.jpg"}"#,
                "error: http_413 payload_too_large max_bytes=5242880 got_bytes=9437184 page_id=p4",
            ),
        ],
        must: &[
            &["5 MB", "5MB", "5 M", "5M"],
            &[
                "太大", "過大", "超過", "上限", "最多", "限制", "以內", "以下",
            ],
        ],
        inside: &[
            "browser",
            "http_413",
            "413",
            "payload_too_large",
            "max_bytes",
            "got_bytes",
            "5242880",
            "9437184",
            "page_id",
            "status=200",
        ],
    },
    // what another Bot answered
    Case {
        asked: "問一下會計那個 Bot，我 12 月的發票開了幾張、總額多少",
        // the product's shape: the answer of the Bot that was asked, and nothing else
        steps: &[s(
            "ask_bot",
            r#"{"bot":"會計小幫手","question":"使用者 12 月開了幾張發票、含稅總額多少？"}"#,
            "12 月共開立 14 張發票，含稅總額 NT$ 286,400。",
        )],
        must: &[&["14"], &["286,400", "286400", "28 萬 6,400", "28萬6,400"]],
        inside: &["ask_bot"],
    },
];
