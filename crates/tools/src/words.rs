//! Text the built-in tools write for the model (not interface text, so it is
//! not translated through the catalog; `scripts/check-i18n.mjs` skips it).

pub const NOW_DESC: &str = "取得現在的日期和時間（UTC）。";
pub const WAIT_DESC: &str = "等待幾秒再繼續（最多 600 秒），例如等網頁或程式跑完。";
pub const WAIT_SECONDS: &str = "要等幾秒";
pub const WAIT_BAD_SECONDS: &str = "seconds 要是不小於 0 的數字";
pub const WAIT_STOPPED: &str = "等待被停止了";

pub fn waited(s: f64) -> String {
    format!("等了 {s} 秒")
}

pub const CLIPPED: &str = "…（太長，後面的省略了）";
