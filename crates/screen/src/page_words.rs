//! What the Bot reads about the pages it opens in the person's browser ([`crate::pages`]); for the model, so not in the
//! catalog.

/// The first page in a window of its own: it will be closed, unless the person is to have it.
pub const OWN_WINDOW: &str = "這是你自己的瀏覽器視窗，這一輪回答完會自動關掉；要留給使用者看或接著用的頁面，回答前用 open_app 加 keep:true（app 寫瀏覽器名字）。";
/// The page stays open.
pub const KEPT: &str = "這個視窗會留著，不會自動關。";
/// The text has letters the desktop's keyboard has no keys for, and the clipboard is not allowed.
pub const NO_CLIPBOARD: &str = "沒有打進去：這個桌面的中文和表情符號要用貼上的，但使用者還沒允許 AnyBot 用剪貼簿。請使用者到「管理 › 機器」對這台按「重試」，在桌面跳出的視窗打開「允許剪貼簿存取」再按「分享」。英文和數字還是可以打。";

/// The page is in the browser's profile that is called as the Bot is.
pub fn own_profile(name: &str) -> String {
    format!("已經是你自己的瀏覽器設定檔「{name}」，不用再從頭像選單切換。")
}
