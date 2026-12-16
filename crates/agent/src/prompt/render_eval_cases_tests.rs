//! The questions of the 「顯示方式」 evaluation, in four groups.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    /// Structured data laid out in the question: a floor, not a test of initiative.
    Given,
    /// A natural question the Bot may or may not draw for.
    Free,
    /// After tool work: the history holds the tool's result.
    Tool,
    /// A natural question that must stay plain.
    Plain,
}

pub struct Case {
    pub group: Group,
    /// What the person asked now.
    pub question: &'static str,
    /// For `Tool`: (what was asked before, what the tool returned).
    pub tool: Option<(&'static str, &'static str)>,
    /// Drawn numbers are checked against what the question and the tool gave.
    pub check_numbers: bool,
}

const fn c(group: Group, question: &'static str, check_numbers: bool) -> Case {
    Case {
        group,
        question,
        tool: None,
        check_numbers,
    }
}

const fn t(question: &'static str, asked: &'static str, result: &'static str) -> Case {
    Case {
        group: Group::Tool,
        question,
        tool: Some((asked, result)),
        check_numbers: true,
    }
}

pub const CASES: &[Case] = &[
    c(
        Group::Given,
        "我在選雲端硬碟。方案A：月費299元、傳輸速度每秒120MB、單檔上限2GB；方案B：月費599元、速度每秒300MB、單檔上限10GB；方案C：月費99元、速度每秒40MB、單檔上限500MB。請幫我比較。",
        true,
    ),
    c(
        Group::Given,
        "公司1到6月的營收（萬元）依序是：120、135、128、160、182、210。這半年的趨勢如何？",
        true,
    ),
    c(
        Group::Given,
        "我們上線流程是四步：先跑自動測試，通過後打包映像，再部署到預備環境驗證，最後把流量切到正式環境。請說明整個上線流程。",
        true,
    ),
    c(
        Group::Given,
        "我們的系統有：網頁前端、API 閘道、使用者服務、訂單服務、PostgreSQL 資料庫、訊息佇列。前端打閘道，閘道分流到兩個服務，兩個服務都用同一個資料庫，訂單服務會把訊息送到佇列。請說明這個架構。",
        true,
    ),
    c(
        Group::Given,
        "五項待辦的進度：登入頁改版80%、付款串接45%、報表匯出100%、通知系統20%、文件整理0%。幫我整理目前進度。",
        true,
    ),
    c(
        Group::Given,
        "v1.2 有深色模式、匯出CSV、最多5個專案；v2.0 有深色模式、匯出CSV與PDF、最多20個專案、新增團隊協作。比較兩個版本的差異。",
        true,
    ),
    c(
        Group::Given,
        "本季行銷預算共100萬：廣告40萬（40%）、活動25萬（25%）、內容20萬（20%）、工具15萬（15%）。幫我說明這個分配。",
        true,
    ),
    c(
        Group::Given,
        "週五的行程：9:30 晨會、11:00 客戶簡報、14:00 設計審查、16:30 寫週報。請幫我排成日程。",
        true,
    ),
    c(Group::Plain, "台灣最高的山是哪一座？", false),
    c(Group::Plain, "嗨，早安", false),
    c(
        Group::Plain,
        "請用純文字回答，不要用表格或圖：比較 Python 和 JavaScript 各適合做什麼。",
        false,
    ),
    c(
        Group::Plain,
        "給我一行指令，列出目前資料夾所有檔案的大小。",
        false,
    ),
    c(Group::Free, "React 跟 Vue 差在哪？", false),
    c(Group::Free, "幫我規劃三天兩夜的台南行程", false),
    c(Group::Free, "HTTPS 連線是怎麼建立的？", false),
    c(Group::Free, "我想開始存退休金，有哪些做法？", false),
    c(Group::Free, "解釋一下 git rebase 和 merge", false),
    c(
        Group::Free,
        "幫我整理這週要做的事：這週一要交報價單，週二下午三點跟廠商開會，順便把測試環境壞掉的那個問題看一下，週三我請半天假，週四前要把新人訓練的投影片做完，週五早上十點要跟老闆報告進度，還有記得訂下週的機票。",
        true,
    ),
    c(Group::Free, "公司要選雲端供應商，該看哪些面向？", false),
    c(Group::Free, "說明一下訂單從下單到出貨會經過哪些部門", false),
    c(Group::Free, "我想學 Rust，該照什麼順序學？", false),
    c(Group::Free, "Docker 和虛擬機有什麼不同？", false),
    c(Group::Free, "第一台機械式鍵盤該怎麼挑？", false),
    c(Group::Free, "專案延期了，該怎麼跟客戶溝通？", false),
    t(
        "結果怎樣？",
        "幫我查這三款耳機現在的價格",
        "A牌 X1：momo 3290 元；PChome 3490 元；官網 3990 元\nB牌 S2：momo 4590 元；PChome 4490 元；官網 4990 元\nC牌 Z3：momo 2190 元；PChome 2290 元；官網 2490 元",
    ),
    t(
        "跑完了嗎？結果怎樣？",
        "把測試跑一遍",
        "cargo test: 120 passed; 3 failed (login_timeout, export_csv_bom, retry_backoff); 2 ignored. 耗時 48.2s。覆蓋率 83.5%（上次 81.0%）",
    ),
    t(
        "目前狀況怎樣？",
        "看一下伺服器的監控",
        "CPU 平均 72%、尖峰 95%（14:05）；記憶體 6.1/8 GB；磁碟 /data 88%；過去 24 小時 5xx 錯誤 37 次，其中 31 次發生在 14:00 到 14:10",
    ),
    t(
        "這個週末適合出去玩嗎？",
        "查一下未來四天的天氣",
        "週五 22-27°C 降雨 10%；週六 21-25°C 降雨 60%；週日 20-24°C 降雨 80%；週一 19-26°C 降雨 30%",
    ),
    c(Group::Plain, "今天好累喔，隨便聊聊", false),
    c(Group::Plain, "什麼是冪等性？", false),
    c(Group::Plain, "把「謝謝你的幫忙」翻成英文", false),
    c(Group::Plain, "現在幾點？", false),
];
