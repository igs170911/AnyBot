//! What the Bot reads about the pages it opens in the person's browser ([`crate::pages`]); for the model, so not in the
//! catalog.

/// The first page in a window of its own: it will be closed, unless the person is to have it.
pub const OWN_WINDOW: &str = "這是你自己的瀏覽器視窗，這一輪回答完會自動關掉；要留給使用者看或接著用的頁面，回答前用 open_app 加 keep:true（app 寫瀏覽器名字）。";
/// The page stays open.
pub const KEPT: &str = "這個視窗會留著，不會自動關。";
/// The text has letters the desktop's keyboard has no keys for, and the clipboard is not allowed.
const NO_CLIPBOARD: &str = "沒有打進去：這個桌面的中文和表情符號要用貼上的，但使用者還沒允許 AnyBot 用剪貼簿。請使用者到「管理 › 機器」對這台按「重試」，在桌面跳出的視窗打開「允許剪貼簿存取」再按「分享」。英文和數字還是可以打。";

/// The program did not come for the text it was told to paste.
const NOT_TAKEN: &str = "還沒打進去：程式一直沒有來拿這段字，後面的 Enter 也沒有按。它可能忙著載入，或是沒有選到框；字也可能晚一點才出現。先看畫面：框裡已經有這段字就不要再打一次，沒有就點一下框再打。";

/// Why one action was not done although the screen works, for these codes of [`crate::NotReady`].
pub fn not_done(code: &str) -> Option<&'static str> {
    match code {
        "own_window" => Some(crate::words::OWN_WINDOW),
        "stops_sharing" => Some(crate::words::STOPS_SHARING),
        "no_clipboard" => Some(NO_CLIPBOARD),
        "not_taken" => Some(NOT_TAKEN),
        _ => None,
    }
}

/// The page is in the browser's profile that is called as the Bot is.
pub fn own_profile(name: &str) -> String {
    format!("已經是你自己的瀏覽器設定檔「{name}」，不用再從頭像選單切換。")
}

#[cfg(test)]
mod tests {
    // INV-screen-14: what is said for text that was not taken is not «the screen is not ready»
    #[test]
    fn text_that_was_not_taken_is_told_with_what_to_do() {
        let said = crate::words::not_ready(&crate::NotReady::new("not_taken"));
        assert!(
            said.starts_with("還沒打進去") && said.contains("不要再打一次"),
            "{said}"
        );
        assert_eq!(super::not_done("no_driver"), None);
    }
}
