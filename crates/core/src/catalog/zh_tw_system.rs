//! Chinese texts of the time zone, backups and updates (FR-set-14, 22～27).

pub(super) static TABLE: &[(&str, &str)] = &[
    ("settings.system.timezone.label", "時區"),
    (
        "settings.system.timezone.help",
        "Bot 的「今天」、日誌、排程和備份都照這個時區",
    ),
    ("err.setting_bad_timezone", "沒有這個時區，請從清單選"),
    ("err.backup_not_db", "這不是備份檔（不是 SQLite 資料庫）"),
    ("err.backup_broken", "備份檔壞掉了，打不開"),
    ("err.backup_not_anybot", "這不是 AnyBot 的備份"),
    (
        "err.backup_too_new",
        "這份備份是比較新的 AnyBot 做的，請先更新",
    ),
    ("err.restore_wrong_key", "還原金鑰不對，秘密解不開"),
    (
        "err.restore_need_key",
        "這是別台電腦的備份，要輸入它的還原金鑰",
    ),
    ("err.backup_not_found", "找不到這份備份"),
    ("err.backup_dir_bad", "資料夾要寫完整路徑（從 / 開始）"),
    ("settings.backup.auto.label", "每天自動備份"),
    (
        "settings.backup.auto.help",
        "在下面的時間把所有東西備份一份",
    ),
    ("settings.backup.time.label", "時間"),
    ("settings.backup.time.help", "每天幾點備份，24 小時制"),
    ("settings.backup.dir.label", "資料夾"),
    (
        "settings.backup.dir.help",
        "空著就存在資料夾的 backups/；可以填外接硬碟或 NAS",
    ),
    ("err.backup_time_bad", "時間要寫成 04:00 這樣（24 小時制）"),
    ("err.backup_failed", "備份沒做成，原因寫在「上次備份」"),
    ("settings.update.auto_check.label", "每天自動檢查"),
    (
        "settings.update.auto_check.help",
        "有新版本時「管理」旁邊出現黃點；要你按「更新」才裝",
    ),
    ("settings.update.source.label", "更新來源"),
    ("settings.update.source.help", "發佈 latest.json 的網址"),
    (
        "err.update_source_bad",
        "更新來源要是 http:// 或 https:// 開頭的網址",
    ),
    ("err.update_no_source", "還沒設定更新來源"),
    ("err.update_download", "下載失敗：{detail}"),
    (
        "err.update_bad_signature",
        "這份發行清單不是 AnyBot 簽的，沒有更新",
    ),
    ("err.update_bad_list", "發行清單看不懂：{detail}"),
    (
        "err.update_no_file",
        "這一版沒有這台電腦能用的程式（{detail}）",
    ),
    ("err.update_too_big", "檔案比清單寫的大，沒有更新"),
    (
        "err.update_bad_checksum",
        "下載的檔案和清單對不上，沒有更新",
    ),
    (
        "err.update_wont_run",
        "新版在這台跑不起來，沒有更新（{detail}）",
    ),
    ("err.update_replace", "換不掉程式檔：{detail}"),
    ("err.update_busy", "正在更新"),
    ("err.update_none", "已是最新版本"),
    (
        "err.update_hand_cannot",
        "這台手腳不能自己更新，請到那台重跑安裝",
    ),
    ("err.update_hand_none", "沒有要更新的手腳"),
    ("err.needs_busy", "正在安裝，等這次裝完再按"),
    ("err.chromium_unavailable", "這個平台沒有可下載的 Chromium"),
    ("err.chromium_download_failed", "沒下載成功：{why}"),
    ("settings.memory.embed.source.label", "記憶的嵌入模型來源"),
    (
        "settings.memory.embed.source.help",
        "內建、區網的 Ollama，或 OpenAI 相容的 embeddings；在記憶頁換",
    ),
    ("settings.memory.embed.provider.label", "嵌入模型的服務"),
    (
        "settings.memory.embed.provider.help",
        "借用「模型」頁已設好的服務（位址和金鑰都在那裡）",
    ),
    ("settings.memory.embed.model.label", "嵌入模型名稱"),
    (
        "settings.memory.embed.model.help",
        "例如 bge-m3、nomic-embed-text",
    ),
    ("err.embed_model_bad", "模型名稱不能太長，也不能有控制字元"),
    ("err.embed_need_provider", "請選一個模型服務和填模型名稱"),
    ("err.embed_provider_gone", "選的模型服務已經不在了"),
    (
        "err.embed_provider_kind",
        "這個服務不是 API 服務，不能做嵌入",
    ),
    ("err.embed_builtin_no_test", "內建模型不用測試"),
    ("err.embed_bad_answer", "服務回的嵌入資料不對（{what}）"),
];
