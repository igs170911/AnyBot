//! Chinese texts of the errors of MCP servers.

pub(super) static TABLE: &[(&str, &str)] = &[
    ("err.mcp_name_taken", "已經有叫「{name}」的 MCP 伺服器"),
    (
        "err.mcp_bad_name",
        "MCP 伺服器的名稱要 1 到 40 個字，只能用英文字母、數字、底線（不能連續兩個）和連字號",
    ),
    (
        "err.mcp_bad_config",
        "MCP 伺服器的設定不完整：本機程式要填指令，遠端的要填 http 或 https 網址",
    ),
    ("err.not_found_mcp", "沒有這個 MCP 伺服器"),
    ("err.mcp_connect_failed", "連不上這個 MCP 伺服器：{why}"),
    ("err.mcp_timeout", "MCP 伺服器太久沒回應"),
    (
        "err.mcp_secret_unreadable",
        "MCP 伺服器設定裡的秘密 {id} 找不到或解不開",
    ),
    ("err.mcp_app_tool_refused", "這個畫面不能叫工具 {tool}"),
    (
        "err.mcp_app_confirm",
        "這個畫面要執行 {tool}，要先經過你同意",
    ),
    ("err.mcp_app_bad_uri", "畫面的網址要用 ui:// 開頭：{uri}"),
    ("err.mcp_app_no_page", "MCP 伺服器沒有給出畫面：{uri}"),
    ("err.mcp_app_server_off", "這個 MCP 伺服器已經關掉了"),
    ("err.mcp_sign_in", "要先登入才能用"),
    ("err.mcp_no_sign_in", "這個伺服器沒有提供登入的方式"),
    ("err.mcp_sign_in_failed", "沒登入成功：{why}"),
    (
        "err.mcp_sign_in_lost",
        "找不到這次登入，可能過太久了，請重新按一次「連接」",
    ),
    ("mcp.back.done", "連好了"),
    ("mcp.back.done_text", "可以關掉這一頁，回到 AnyBot。"),
    ("mcp.back.failed", "沒有連成功"),
];
