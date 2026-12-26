//! The button texts that send what is in a box, one list for the browser tool and the screen tool.

/// Button texts that send what is in the box; the whole text must be one of these, in lower case (FR-br-16).
pub const SEND_WORDS: &[&str] = &[
    "送出", "發佈", "發布", "發文", "傳送", "貼文", "張貼", "回覆", "回應", "留言", "post", "send",
    "publish", "submit", "reply", "comment",
];

/// Whether `label` is exactly one of the send words (spaces at the ends and case ignored), FR-br-16.
pub fn is_send_word(label: &str) -> bool {
    SEND_WORDS.contains(&label.trim().to_lowercase().as_str())
}

/// Told to the model when the same words went out a moment ago from a page that is no article.
pub const JUST_SENT: &str =
    "沒有送出：同樣的內容剛剛已經送出過了，不要重複發。要發別的內容，換掉輸入框裡的字就可以送。";
