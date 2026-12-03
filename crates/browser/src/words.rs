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
