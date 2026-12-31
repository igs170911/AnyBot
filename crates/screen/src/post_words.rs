//! What the screen tool tells the model about sending words with the user's own login, and about numbers that no
//! longer point at what they did (#685). Text for the model, not interface text.

/// A send was found but the address of the page cannot be read: nothing was checked against earlier posts.
pub const NO_ADDRESS: &str = "這次送出沒有查「是不是已經回過」：讀不到瀏覽器的網址，也沒有視窗標題可以認這一頁（或不是瀏覽器），所以也不會記下來。要自己確認這一篇沒回過再送。";

/// Not sent: the words are still in the box.
pub const NOT_SENT: &str = "沒有送出：輸入框裡還有你的字。先看一下畫面哪裡擋住了，不要連按。";

/// A send was found in a browser whose address cannot be read: the page is told by its window title, and only the
/// same words at the same title count as a repeat.
pub const TITLE_ONLY: &str = "（讀不到網址，改用視窗標題加你送的字防重複）";

/// Sent, but nothing on the screen shows it yet.
pub const UNCONFIRMED: &str = "還沒確認送出：畫面上看不到這段字出現，也看不出輸入框清空。先 screenshot 或用 wait 等這段字出現，確認真的沒發出去才可以再送，不要直接重送。";

/// Refuse a second reply at the same address.
pub fn already_replied(days: i64, url: &str) -> String {
    let when = if days <= 0 {
        "今天".to_owned()
    } else {
        format!("{days} 天前")
    };
    format!(
        "沒有送出：這個帳號{when}已經在這個頁面回過了（{url}）。不要再送，換下一篇；真的要再回，請使用者自己手動發。"
    )
}

/// What a page is called when only its window title is known.
pub fn by_title(title: &str) -> String {
    format!("視窗標題「{title}」")
}

/// The post log could not be read: a send is not let through blind.
pub fn log_unreadable(why: &str) -> String {
    format!("沒有送出：讀不到發文紀錄（{why}），不能確認這一篇有沒有回過。")
}

/// A confirmed send was written down; `note` says how the page was told.
pub fn sent_ok(url: &str, note: &str) -> String {
    format!("已確認送出，並記下{note}：這個帳號在 {url} 回過了，同一篇不要再回。")
}

/// A confirmed send from a page many posts go out from (a home page, a compose page, a chat).
pub fn sent_here(url: &str) -> String {
    format!("已確認送出，並記下：這個帳號在 {url} 發了這一則。")
}

/// A confirmed send could not be written down.
pub fn log_failed(why: &str) -> String {
    format!("已確認送出，但發文紀錄寫不進去（{why}）：同一篇不要再回，並告訴使用者。")
}

/// An element number whose element is gone or is now another one: nothing is clicked.
pub fn stale_number(n: u32, was: &str, now: Option<&str>) -> String {
    let now = now.map_or_else(|| "已經不見了".to_owned(), |w| format!("現在是「{w}」"));
    format!(
        "畫面變了，[{n}]（原本是「{was}」）{now}，所以什麼都沒有做（沒有點、沒有打字）。下面是現在的畫面和編號，照它再做一次。"
    )
}

/// A point whose surroundings are not what the Bot saw when it chose it: nothing is clicked.
pub fn stale_spot(x: i64, y: i64) -> String {
    format!(
        "畫面變了，({x}, {y}) 附近已經不是你看到的樣子，所以什麼都沒有做（沒有點、沒有拖）。先 screenshot 重看，再照新畫面做。"
    )
}

/// The box cannot be read, so whether all the Bot's words are in it is not known: told once before a send.
pub const BOX_UNREAD: &str = "還沒有送出：讀不到輸入框裡的字，不能替你確認是不是完整。先 screenshot，一行一行看你打的字和連結是不是都在框裡；都在，再送一次就會送出；少了字，按 ctrl+a 全選，整段重打。";

/// Nothing was read of the window in front, though other windows on the screen told their elements.
pub const FRONT_UNREAD: &str = "最前面的視窗沒有讀到元件，只能看圖用座標。";

/// Which of the pictures of a window nothing can be read of this is.
pub fn picture_number(n: u32) -> String {
    format!("這是第 {n} 種畫面（號碼一樣，就是畫面幾乎沒變）。")
}

/// The desktop's accessibility service is not there: said once a turn, before what the look gave.
pub const NO_ACCESSIBILITY: &str = "注意：這台桌面的無障礙服務連不上，所以每個視窗的元件和字都讀不到，不是這個視窗沒有元件。看畫面、捲動照常用截圖做；要打字送出的工作先停，跟使用者說「無障礙服務連不上，請把這台電腦的桌面登出再登入」。";

/// Something that may send words in a browser nothing can be read of: not done. `missing`: because the desktop's
/// accessibility service is not there.
pub fn unread_send(missing: bool) -> String {
    let (why, then) = if missing {
        (
            "這台桌面的無障礙服務連不上，每個視窗的字都讀不到",
            "跟使用者說「無障礙服務連不上，請把這台電腦的桌面登出再登入」",
        )
    } else {
        (
            "這個瀏覽器視窗裡的字讀不到",
            "先 screenshot 再看一次（可能還沒準備好）；還是讀不到，就跟使用者說「這個瀏覽器要整個關掉再開，AnyBot 才讀得到裡面的字」",
        )
    };
    format!(
        "沒有做：{why}，不能確認打的字完不完整，這一下又可能把它送出去。這一篇先不要送。{then}。要打網址，先按 ctrl+l 再打；要離開這一頁也是這樣。要清掉打的字，按 ctrl+a 再按 Delete，之後就可以點別的。"
    )
}

/// The action before this one failed: nothing is typed or entered until the Bot looked.
pub const AFTER_FAILURE: &str = "沒有做：你上一個動作沒有成功，現在打字或按 Enter 會進到你沒想到的地方，甚至直接送出去。先 screenshot 看現在的畫面，再決定下一步。";

/// The box does not hold all the Bot put into it.
pub fn not_whole(line: &str) -> String {
    format!(
        "沒有送出：輸入框裡的字不完整，少了（或只剩一部分）這一行：「{line}」。點輸入框、按 ctrl+a 全選，用 type 把整段一次重打，再看一次框裡的字。這個網站自己會改寫的字，就照框裡的樣子打。"
    )
}

/// The notes' links could not be read: a send is not let through blind.
pub fn links_unreadable(why: &str) -> String {
    format!("沒有送出：讀不到筆記裡的連結（{why}），不能確認框裡的連結完不完整。")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn post_wording_helpers_format_every_branch() {
        assert!(already_replied(0, "https://a.test").contains("今天"));
        assert!(already_replied(3, "https://a.test").contains("3 天前"));
        assert!(by_title("Inbox").contains("Inbox"));
        assert!(log_unreadable("disk full").contains("disk full"));
        assert!(links_unreadable("disk full").contains("disk full"));
        assert!(not_whole("防踢被").contains("防踢被"));
        assert!(sent_ok("https://a.test", TITLE_ONLY).contains(TITLE_ONLY));
        assert!(sent_here("x.test/home").contains("x.test/home"));
        assert!(log_failed("readonly").contains("readonly"));
        assert!(stale_number(2, "送出", None).contains("已經不見了"));
        assert!(stale_number(2, "送出", Some("取消")).contains("取消"));
        assert!(stale_spot(3, 4).contains("(3, 4)"));
        assert!(picture_number(7).contains(" 7 "));
        assert!(
            unread_send(true).contains("無障礙服務") && !unread_send(false).contains("無障礙服務")
        );
    }
}
