//! The shell's words in Traditional Chinese.

pub(super) const TABLE: &[(&str, &str)] = &[
    ("setup.title", "連到你的 AnyBot"),
    ("setup.lead", "輸入那台主機的位址，之後打開就直接連上。"),
    ("setup.address", "主機位址"),
    ("setup.placeholder", "例如 10.0.0.5:7700"),
    ("setup.connect", "連線"),
    ("setup.choose", "要在哪裡用 AnyBot？"),
    ("setup.local", "用這台電腦"),
    (
        "setup.local_lead",
        "AnyBot 在這台電腦上跑，資料也存在這台，不用連到別的地方。",
    ),
    ("setup.local_go", "用這台電腦"),
    ("setup.other", "連到別台"),
    (
        "setup.local_failed",
        "這台電腦的 AnyBot 沒有啟動起來，請再試一次或輸入別台的位址",
    ),
    ("setup.empty", "請輸入主機位址"),
    ("setup.bad", "看不懂這個位址：{address}"),
    (
        "setup.unreachable",
        "連不上 {address}：主機有開嗎？位址和連接埠對嗎？",
    ),
    ("setup.not_anybot", "{address} 不是 AnyBot"),
    ("trust.title", "這台還沒信任 AnyBot 根憑證"),
    (
        "trust.lead",
        "{address} 用 AnyBot 自己發的憑證連線。每台電腦信任一次就好，之後到期、換 IP 都自動處理。",
    ),
    ("trust.fingerprint", "根憑證指紋："),
    (
        "trust.compare",
        "跟主機「管理 › 系統 › 連線」上的根憑證指紋一樣，才確定沒連錯台。",
    ),
    ("trust.open", "打開根憑證"),
    ("trust.mac1", "打開後加入「鑰匙圈存取」的「系統」"),
    (
        "trust.mac2",
        "在鑰匙圈雙擊「AnyBot 根憑證」› 信任 › 選「永遠信任」，再按下面的「重試」",
    ),
    (
        "trust.linux",
        "在終端機執行這一行（要輸入密碼），再重開 AnyBot：",
    ),
    (
        "trust.no_root",
        "抓不到主機的根憑證：主機的 https 是不是用自己上傳的憑證？",
    ),
    ("trust.install", "信任並連線"),
    (
        "trust.password",
        "按下去之後，系統會請你輸入一次這台電腦的密碼。",
    ),
    ("trust.failed", "沒有信任成功：{why}。也可以自己加："),
    (
        "trust.still",
        "根憑證已經信任了，但這台電腦還是不接受主機的 https 憑證（可以改用 http:// 開頭的位址連線）",
    ),
    ("trust.retry", "重試"),
    ("trust.other", "換一個位址"),
    ("tray.open", "打開 AnyBot"),
    ("tray.host", "換主機…"),
    ("tray.quit", "結束 AnyBot"),
    ("access.title", "讓 AnyBot 能操作這台電腦"),
    (
        "access.lead",
        "Bot 要看畫面、幫你點和打字，需要 macOS 的兩個開關。設定已經幫你打開到那一頁。",
    ),
    ("access.accessibility", "輔助使用（點和打字）"),
    ("access.screen", "螢幕錄影（看畫面）"),
    ("access.on", "已開啟"),
    ("access.open", "打開設定"),
    (
        "access.how",
        "在清單裡把「AnyBot」的開關打開就好，這頁會自己往下走。macOS 問要不要「結束並重新開啟」時按它，AnyBot 會自己回來。",
    ),
    ("access.skip", "先跳過（Bot 暫時不能操作電腦）"),
];
