//! What the Bot reads about the pages it opens in the person's browser ([`crate::pages`]); for the model, so not in the
//! catalog.

/// The first page in a window of its own: it will be closed, unless the person is to have it.
pub const OWN_WINDOW: &str = "這是你自己的瀏覽器視窗，這一輪回答完會自動關掉；要留給使用者看或接著用的頁面，回答前用 open_app 加 keep:true（app 寫瀏覽器名字）。";
/// The page stays open.
pub const KEPT: &str = "這個視窗會留著，不會自動關。";
